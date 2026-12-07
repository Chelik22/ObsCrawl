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
    for candidate in [
        PathBuf::from(r"D:\bin\obscura\obscura.exe"),
        PathBuf::from("/usr/local/bin/obscura"),
        PathBuf::from("/usr/bin/obscura"),
    ] {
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
    fetch_page(engine, url, dump, timeout_secs, stealth, None, None, None)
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

/// Smart Markdown fetch: try the fast path first (return right after the
/// page's load event), and only re-request with the engine's adaptive settle
/// when the fast dump looks thin, which is how JS-only pages come back.
/// Server-rendered sites (Wikipedia, GitHub) pay the fast price; JS pages
/// still get their content, at the cost of a second call.
pub fn fetch_markdown_auto(
    engine: &PathBuf,
    url: &str,
    timeout_secs: u64,
    stealth: bool,
    user_agent: Option<&str>,
    selector: Option<&str>,
) -> Result<String> {
    let fast = fetch_page(
        engine,
        url,
        "markdown",
        timeout_secs,
        stealth,
        user_agent,
        selector,
        Some(0),
    )?;
    if !is_thin_markdown(&fast) {
        return Ok(fast);
    }
    fetch_page(engine, url, "markdown", timeout_secs, stealth, user_agent, selector, None)
}

/// `obscura fetch <url> --eval <expr>` for command-level eval access.
pub fn fetch_eval(
    engine: &PathBuf,
    url: &str,
    eval: &str,
    timeout_secs: u64,
    stealth: bool,
    user_agent: Option<&str>,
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
