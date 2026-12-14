//! Locating and driving the Obscura engine binary.
//!
//! ObsCrawl performs no network I/O of its own: every byte that crosses the
//! wire goes through `obscura` (fetch/scrape/serve), so transport behaviour,
//! SSRF protection, and stealth mode are the engine's, not ours.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};

/// Timeout budget for one engine invocation, plus a small grace for process
/// teardown on top of the engine's own `--timeout`.
pub fn engine_timeout(seconds: u64) -> Duration {
    Duration::from_secs(seconds.saturating_add(10))
}

/// Install spots checked after `--engine` and `OBSCURA_BIN`: next to the
/// obscrawl binary itself (release archives ship both side by side, also in
/// an `obscura/` subfolder), then the usual Unix prefixes.
fn well_known_paths() -> Vec<PathBuf> {
    let exe_name = if cfg!(windows) { "obscura.exe" } else { "obscura" };
    let mut out = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) {
        out.push(dir.join(exe_name));
        out.push(dir.join("obscura").join(exe_name));
    }
    if !cfg!(windows) {
        out.push(PathBuf::from("/usr/local/bin/obscura"));
        out.push(PathBuf::from("/usr/bin/obscura"));
    }
    out
}

/// Resolve the `obscura` executable: `--engine` flag, then `OBSCURA_BIN`,
/// then well-known installs, then PATH.
pub fn resolve_engine(explicit: Option<&str>) -> Result<PathBuf> {
    if let Some(p) = explicit {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return Ok(pb);
        }
        bail!("--engine path does not exist: {p}");
    }
    if let Ok(p) = std::env::var("OBSCURA_BIN") {
        let pb = PathBuf::from(&p);
        if pb.exists() {
            return Ok(pb);
        }
        bail!("OBSCURA_BIN points to a missing file: {p}");
    }
    for candidate in well_known_paths() {
        if candidate.exists() {
            return Ok(candidate);
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in ["obscura.exe", "obscura"] {
                let candidate = dir.join(name);
                if candidate.exists() {
                    return Ok(candidate);
                }
            }
        }
    }
    bail!(
        "Obscura binary not found. Install it from https://github.com/h4ckf0r0day/obscura/releases \
         and pass --engine <path> or set OBSCURA_BIN, or add it to PATH."
    )
}

pub struct Captured {
    pub status_ok: bool,
    pub stdout: String,
    pub stderr_tail: String,
}

/// Only http(s) may be fetched: the engine also accepts `file://`, which
/// would turn fetch/MCP into a local-file reader for a prompt-injected
/// agent. This is ObsCrawl's own guard — the engine's SSRF shield only
/// covers network addresses, not schemes.
pub fn ensure_http_url(url: &str) -> Result<()> {
    let parsed = url::Url::parse(url).context("invalid URL")?;
    match parsed.scheme() {
        "http" | "https" => Ok(()),
        other => bail!(
            "only http(s) URLs are supported, got scheme '{other}'; \
             file and other schemes are blocked"
        ),
    }
}

/// Spawn, stream-capture stdout/stderr on reader threads (no pipe-buffer
/// deadlocks on large dumps), kill past the deadline.
pub fn run_captured(cmd: &mut Command, timeout: Duration) -> Result<Captured> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().context("failed to spawn the obscura binary")?;
    let mut stdout_pipe = child.stdout.take().context("no stdout pipe")?;
    let mut stderr_pipe = child.stderr.take().context("no stderr pipe")?;
    let stdout_handle = thread::spawn(move || {
        let mut buf = String::new();
        let _ = std::io::Read::read_to_string(&mut stdout_pipe, &mut buf);
        buf
    });
    let stderr_handle = thread::spawn(move || {
        let mut buf = String::new();
        let _ = std::io::Read::read_to_string(&mut stderr_pipe, &mut buf);
        buf
    });

    let started = Instant::now();
    let status = loop {
        match child.try_wait()? {
            Some(status) => break status,
            None => {
                if started.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    bail!("obscura did not finish within {:.0}s", timeout.as_secs_f32());
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
    };
    let stdout = stdout_handle.join().unwrap_or_default();
    let mut stderr = stderr_handle.join().unwrap_or_default();
    // Keep only the last lines: engine banners and errors live at the end.
    // Cut on a char boundary: engine stderr is not guaranteed ASCII and a
    // byte-boundary slice would panic mid-multi-byte-character.
    if stderr.len() > 800 {
        let mut cut = stderr.len() - 800;
        while cut > 0 && !stderr.is_char_boundary(cut) {
            cut -= 1;
        }
        let boundary = stderr[cut..]
            .find('\n')
            .map(|i| cut + i + 1)
            .unwrap_or(cut);
        stderr = stderr[boundary..].to_string();
    }
    Ok(Captured {
        status_ok: status.success(),
        stdout,
        stderr_tail: stderr,
    })
}

/// `obscura fetch <url> --dump <dump>` with optional User-Agent override,
/// CSS selector narrowing, and fixed post-load settle (`--wait`); stderr
/// tail is attached to errors so engine refusals are readable.
/// `wait_secs = None` keeps the engine's adaptive settle (up to 5 s).
pub fn fetch_page(
    engine: &PathBuf,
    url: &str,
    dump: &str,
    timeout_secs: u64,
    stealth: bool,
    user_agent: Option<&str>,
    selector: Option<&str>,
    wait_secs: Option<u64>,
    proxy: Option<&str>,
    timezone: Option<&str>,
    storage_dir: Option<&std::path::Path>,
) -> Result<String> {
    ensure_http_url(url)?;
    let mut cmd = Command::new(engine);
    cmd.arg("fetch")
        .args(["--dump", dump, "--quiet"])
        .args(["--timeout", &timeout_secs.max(1).to_string()]);
    if stealth {
        cmd.arg("--stealth");
    }
    if let Some(ua) = user_agent {
        cmd.args(["--user-agent", ua]);
    }
    if let Some(sel) = selector {
        cmd.args(["--selector", sel]);
    }
    if let Some(wait) = wait_secs {
        cmd.args(["--wait", &wait.to_string()]);
    }
    if let Some(proxy) = proxy {
        cmd.args(["--proxy", proxy]);
    }
    // Works on Linux (TZ env feeds V8/ICU); a no-op on Windows hosts, where
    // ICU reads the system API. Kept for session pools on servers.
    if let Some(tz) = timezone {
        cmd.env("OBSCURA_TIMEZONE", tz);
    }
    if let Some(dir) = storage_dir {
        cmd.args(["--storage-dir", &dir.to_string_lossy()]);
    }
    // `--` ends the flag section: a URL like `-x` can never be parsed as a
    // flag by the engine.
    cmd.arg("--").arg(url);
    let captured = run_captured(&mut cmd, engine_timeout(timeout_secs))?;
    if !captured.status_ok {
        bail!(
            "obscura fetch failed for {url} (dump={dump}): {}",
            captured.stderr_tail.trim()
        );
    }
    Ok(captured.stdout)
}

/// `obscura fetch <url> --dump <dump>` with default identity — the common
/// path used by map.
pub fn fetch_dump(
    engine: &PathBuf,
    url: &str,
    dump: &str,
    timeout_secs: u64,
    stealth: bool,
) -> Result<String> {
    fetch_page(
        engine,
        url,
        dump,
        timeout_secs,
        stealth,
        None,
        None,
        None,
        None,
        None,
        None,
    )
}

/// A raw body through the engine — used for robots.txt and sitemaps.
pub fn fetch_original(engine: &PathBuf, url: &str, timeout_secs: u64) -> Result<String> {
    fetch_dump(engine, url, "original", timeout_secs, false)
}

/// Markdown dumps shorter than this are treated as "content probably renders
/// after the load event" and trigger the safe re-request.
pub const THIN_MARKDOWN_CHARS: usize = 1000;

pub fn is_thin_markdown(md: &str) -> bool {
    md.trim().chars().count() < THIN_MARKDOWN_CHARS
}

/// Block/stub pages are small (the walls we saw were 84 B to 6 KB), so the
/// marker check is gated on size: an article *about* captchas will not
/// false-positive, a 264-byte rate-limit stub will.
pub fn is_block_page(dump: &str) -> bool {
    if dump.trim().chars().count() > 6000 {
        return false;
    }
    let lower = dump.to_lowercase();
    const MARKERS: &[&str] = &[
        "captcha",
        "unusual traffic",
        "access denied",
        "verify you are",
        "are you a robot",
        "just a moment",
        "checking your browser",
        "attention required",
        "not able to serve",
        "press & hold",
        "enable javascript and cookies",
        "request blocked",
    ];
    MARKERS.iter().any(|m| lower.contains(m))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_page_detection_catches_known_walls() {
        let hn_stub = "Sorry, we're not able to serve your requests this quickly. reload";
        assert!(is_block_page(hn_stub));
        let cloudflare = "<html><head><title>Just a moment...</title></head><body>Checking your browser before accessing</body></html>";
        assert!(is_block_page(cloudflare));
        let pixel_stub = "[Skip to main content](#main-content) ![](https://id.rlcdn.com/472486.gif)";
        // No marker: not flagged (site-specific walls need escalation anyway).
        assert!(!is_block_page(pixel_stub));
    }

    #[test]
    fn normal_pages_are_not_block_pages() {
        let article = "Web scraping is data scraping used for extracting data from \
                       websites. It has many paragraphs of real content.";
        let long_article = article.repeat(120);
        // The size gate protects topical articles that mention the markers.
        assert!(!is_block_page(&long_article));
        // A normal small page without markers is clean too.
        let plain_small = "Example Domain. This domain is for use in illustrative \
                           examples in documents.";
        assert!(!is_block_page(plain_small));
    }
}

/// Escalation policy for one page. Returns the best Markdown dump.
///
/// - Level 0: fast fetch right after `load`. A normal page stops here.
/// - Block page (captcha, rate-limit stub, ...): stealth fast, then stealth
///   with the adaptive settle.
/// - Merely thin (short, no wall markers): the content may render after
///   `load`, so retry once with the adaptive settle in the same mode. If
///   it is still short and not a wall, the page is genuinely short (a login
///   form, a stub article) and is returned as is: stealth would not help
///   and only costs seconds.
///
/// The proxy (user-supplied) rides on every attempt.
pub fn fetch_markdown_auto(
    engine: &PathBuf,
    url: &str,
    timeout_secs: u64,
    stealth: bool,
    user_agent: Option<&str>,
    selector: Option<&str>,
    proxy: Option<&str>,
    timezone: Option<&str>,
    storage_dir: Option<&std::path::Path>,
) -> Result<String> {
    run_ladder(url, stealth, |settle, with_stealth| {
        fetch_page(
            engine,
            url,
            "markdown",
            timeout_secs,
            with_stealth,
            user_agent,
            selector,
            settle,
            proxy,
            timezone,
            storage_dir,
        )
    })
}

/// The ladder itself, with the engine call injected so tests can count
/// attempts. `attempt(settle, stealth)`: `Some(0)` = fast, `None` = adaptive.
fn run_ladder<F>(url: &str, stealth: bool, mut attempt: F) -> Result<String>
where
    F: FnMut(Option<u64>, bool) -> Result<String>,
{
    let l0 = attempt(Some(0), stealth)?;
    if !is_thin_markdown(&l0) && !is_block_page(&l0) {
        return Ok(l0);
    }

    if !is_block_page(&l0) {
        // Thin but no wall: give late-rendering content a chance.
        let settled = attempt(None, stealth)?;
        if !is_thin_markdown(&settled) && !is_block_page(&settled) {
            eprintln!("[fetch] {url}: adaptive settle filled the page");
            return Ok(settled);
        }
        if !is_block_page(&settled) {
            // Genuinely short page: keep the longer of the two dumps.
            return Ok(if settled.trim().len() >= l0.trim().len() {
                settled
            } else {
                l0
            });
        }
        // The settle surfaced a wall: fall through to stealth below.
    }

    // A wall was seen. Stealth fast first (skipped when already stealth:
    // it would repeat the call), then stealth with the adaptive settle.
    let wall = |s: &str| is_thin_markdown(s) || is_block_page(s);
    if !stealth {
        let l1 = attempt(Some(0), true)?;
        if !wall(&l1) {
            eprintln!("[fetch] {url}: stealth got past the wall");
            return Ok(l1);
        }
    }
    let l2 = attempt(None, true)?;
    if wall(&l2) {
        eprintln!("[fetch] {url}: all escalation levels exhausted (thin dump or block page)");
    } else {
        eprintln!("[fetch] {url}: stealth + adaptive settle got past the wall");
    }
    Ok(l2)
}

#[cfg(test)]
mod ladder_tests {
    use super::*;

    fn long_page() -> String {
        "Real article content. ".repeat(80)
    }

    #[test]
    fn normal_page_takes_one_attempt() {
        let mut calls = Vec::new();
        let out = run_ladder("u", false, |settle, st| {
            calls.push((settle, st));
            Ok(long_page())
        })
        .unwrap();
        assert_eq!(calls, vec![(Some(0), false)]);
        assert!(!is_thin_markdown(&out));
    }

    #[test]
    fn short_page_without_wall_never_goes_stealth() {
        let mut calls = Vec::new();
        let out = run_ladder("u", false, |settle, st| {
            calls.push((settle, st));
            Ok("# Login\n\nUsername Password".to_string())
        })
        .unwrap();
        assert_eq!(calls, vec![(Some(0), false), (None, false)]);
        assert!(out.contains("Login"));
    }

    #[test]
    fn late_rendering_page_is_filled_by_settle() {
        let mut calls = Vec::new();
        let out = run_ladder("u", false, |settle, st| {
            calls.push((settle, st));
            Ok(if settle.is_none() { long_page() } else { "Loading...".into() })
        })
        .unwrap();
        assert_eq!(calls, vec![(Some(0), false), (None, false)]);
        assert!(!is_thin_markdown(&out));
    }

    #[test]
    fn wall_escalates_to_stealth() {
        let mut calls = Vec::new();
        let out = run_ladder("u", false, |settle, st| {
            calls.push((settle, st));
            Ok(if st { long_page() } else { "Just a moment... checking your browser".into() })
        })
        .unwrap();
        assert_eq!(calls, vec![(Some(0), false), (Some(0), true)]);
        assert!(!is_block_page(&out));
    }

    #[test]
    fn stubborn_wall_uses_all_levels() {
        let mut calls = 0;
        run_ladder("u", false, |_, _| {
            calls += 1;
            Ok("captcha".to_string())
        })
        .unwrap();
        assert_eq!(calls, 3);
    }
}

/// `obscura fetch <url> --eval <expr>` for command-level eval access.
pub fn fetch_eval(
    engine: &PathBuf,
    url: &str,
    eval: &str,
    timeout_secs: u64,
    stealth: bool,
    user_agent: Option<&str>,
    proxy: Option<&str>,
    timezone: Option<&str>,
) -> Result<String> {
    ensure_http_url(url)?;
    let mut cmd = Command::new(engine);
    cmd.arg("fetch")
        .arg("--eval")
        .arg(eval)
        .arg("--quiet")
        .args(["--timeout", &timeout_secs.max(1).to_string()]);
    if stealth {
        cmd.arg("--stealth");
    }
    if let Some(ua) = user_agent {
        cmd.args(["--user-agent", ua]);
    }
    if let Some(proxy) = proxy {
        cmd.args(["--proxy", proxy]);
    }
    if let Some(tz) = timezone {
        cmd.env("OBSCURA_TIMEZONE", tz);
    }
    cmd.arg("--").arg(url);
    let captured = run_captured(&mut cmd, engine_timeout(timeout_secs))?;
    if !captured.status_ok {
        bail!(
            "obscura fetch failed for {url}: {}",
            captured.stderr_tail.trim()
        );
    }
    Ok(captured.stdout)
}

/// `obscura fetch <url> --screenshot <file>` — full-page PNG capture.
/// Returns the engine's stdout (capture envelope JSON) on success.
pub fn screenshot(
    engine: &PathBuf,
    url: &str,
    output: &std::path::Path,
    timeout_secs: u64,
    stealth: bool,
    user_agent: Option<&str>,
    proxy: Option<&str>,
    timezone: Option<&str>,
) -> Result<String> {
    ensure_http_url(url)?;
    let mut cmd = Command::new(engine);
    cmd.arg("fetch")
        .arg("--screenshot")
        .arg(output)
        .args(["--timeout", &timeout_secs.max(1).to_string()])
        .arg("--quiet");
    if stealth {
        cmd.arg("--stealth");
    }
    if let Some(ua) = user_agent {
        cmd.args(["--user-agent", ua]);
    }
    if let Some(proxy) = proxy {
        cmd.args(["--proxy", proxy]);
    }
    if let Some(tz) = timezone {
        cmd.env("OBSCURA_TIMEZONE", tz);
    }
    cmd.arg("--").arg(url);
    let captured = run_captured(&mut cmd, engine_timeout(timeout_secs))?;
    if !captured.status_ok {
        bail!(
            "obscura screenshot failed for {url}: {}",
            captured.stderr_tail.trim()
        );
    }
    if !output.exists() {
        bail!("engine reported success but {} is missing", output.display());
    }
    Ok(captured.stdout)
}

/// `obscura --version`, tolerating builds that do not implement it.
/// Bounded so a hung engine cannot hang `doctor`.
pub fn engine_version(engine: &PathBuf) -> String {
    let mut cmd = Command::new(engine);
    cmd.arg("--version");
    match run_captured(&mut cmd, Duration::from_secs(3)) {
        Ok(captured) if captured.status_ok => captured.stdout.trim().to_string(),
        _ => "version unknown".to_string(),
    }
}
