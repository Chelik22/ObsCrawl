//! `obscrawl crawl` — breadth-first site traversal on top of engine fetches.
//!
//! One Markdown dump per page: content and the link frontier come from the
//! same dump (links are extracted from the cleaned Markdown, where they are
//! already absolute). One engine spawn per page, depth-limited frontier,
//! robots.txt compliance (with crawl-delay), real per-host pacing,
//! optional session pool for per-worker identities, and change tracking
//! (unchanged pages are not rewritten).
//! Scope semantics mirror firecrawl-local: stay under the start path by
//! default, widen to the whole host with `--entire-domain`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::LazyLock;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use regex::Regex;
use serde::Serialize;

use crate::engine;
use crate::sessions::SessionPool;
use crate::util;

pub struct CrawlOptions {
    pub limit: usize,
    pub max_depth: usize,
    pub concurrency: usize,
    pub delay_ms: u64,
    pub include: Option<regex::Regex>,
    pub exclude: Option<regex::Regex>,
    pub entire_domain: bool,
    pub stealth: bool,
    pub timeout_secs: u64,
    pub ignore_robots: bool,
    pub user_agent: Option<String>,
    pub proxy: Option<String>,
    pub timezone: Option<String>,
    /// Session pool: per-worker identities (proxy/user-agent/timezone/
    /// storage-dir/stealth), rotated round-robin across workers.
    pub sessions: Option<Arc<SessionPool>>,
    /// CSS selector for the "next page" link; after each page ObsCrawl asks
    /// the engine for that link's href and queues it with priority.
    pub follow: Option<String>,
    /// Skip rewriting pages whose content hash did not change since the
    /// previous crawl into the same out_dir.
    pub track_changes: bool,
    /// Fixed post-load settle per fetch, seconds. `None` = smart fetch
    /// (fast-first with the safe re-request); a fixed value trades patience
    /// for crawl throughput.
    pub wait_secs: Option<u64>,
    pub out_dir: PathBuf,
}

#[derive(Serialize, Clone)]
struct PageRecord {
    url: String,
    file: String,
    depth: usize,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unchanged: bool,
}

#[derive(Serialize)]
struct CrawlIndex {
    generated_at: String,
    start: String,
    pages: Vec<PageRecord>,
}

struct RobotsVerdict {
    allowed: bool,
    crawl_delay_ms: Option<u64>,
}

/// Real per-host pacing: requests to one host are spaced at least
/// `delay_ms` apart, no matter how many workers are in flight.
struct HostPacer {
    last_scheduled: Mutex<HashMap<String, Instant>>,
}

impl HostPacer {
    fn new() -> Self {
        Self {
            last_scheduled: Mutex::new(HashMap::new()),
        }
    }

    fn wait(&self, host: &str, delay_ms: u64) {
        if delay_ms == 0 {
            return;
        }
        let delay = Duration::from_millis(delay_ms);
        // Reserve the next free slot for this request and sleep until it
        // opens. No loop: re-reading the map after the sleep would make a
        // worker wait on its own reservation forever.
        let sleep_for = {
            let mut map = self.lock();
            let now = Instant::now();
            let free_at = match map.get(host) {
                Some(&t) if t > now => t,
                _ => now,
            };
            map.insert(host.to_string(), free_at + delay);
            free_at.saturating_duration_since(now)
        };
        if !sleep_for.is_zero() {
            thread::sleep(sleep_for);
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Instant>> {
        // A poisoned lock still holds valid scheduling data; recover instead
        // of cascading a panic through every worker.
        self.last_scheduled.lock().unwrap_or_else(|p| p.into_inner())
    }
}

static CRAWL_DELAY_RE: LazyLock<Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?im)^\s*crawl-delay\s*:\s*([0-9]+(?:\.[0-9]+)?)").expect("static regex")
});

/// robots.txt per host, loaded through the engine like any page.
/// The parsed robot and the raw crawl-delay stay cached per host.
struct RobotsCache {
    engine: PathBuf,
    timeout_secs: u64,
    ignore: bool,
    scheme: String,
    user_agent: Option<String>,
    proxy: Option<String>,
    cache: Mutex<HashMap<String, RobotsEntry>>,
}

const USER_AGENT: &str = "ObsCrawl";

/// Parsed robots.txt plus its raw Crawl-delay (ms), cached per host.
type RobotsEntry = Arc<(Option<texting_robots::Robot>, Option<u64>)>;
/// One crawled page: (url, depth, markdown, content hash, next links, followed "next page").
type PageResult = (String, usize, String, u64, Vec<String>, Option<String>);

impl RobotsCache {
    fn new(
        engine: PathBuf,
        timeout_secs: u64,
        ignore: bool,
        scheme: String,
        user_agent: Option<String>,
        proxy: Option<String>,
    ) -> Self {
        Self {
            engine,
            timeout_secs,
            ignore,
            scheme,
            // The file must be downloaded with the same UA the rules are
            // parsed for, otherwise the allowlist may not match the client.
            user_agent: Some(user_agent.unwrap_or_else(|| USER_AGENT.to_string())),
            proxy,
            cache: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, RobotsEntry>> {
        // A poisoned lock still holds valid data; recover instead of
        // cascading a panic through every worker.
        self.cache.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn verdict(&self, host: &str, path: &str) -> RobotsVerdict {
        if self.ignore {
            return RobotsVerdict {
                allowed: true,
                crawl_delay_ms: None,
            };
        }
        // Fast path: another worker may have cached the robot already.
        let quick = self.lock().get(host).cloned();
        let cached = match quick {
            Some(c) => c,
            None => {
                // Fetch outside any lock: a slow robots.txt on one host must
                // not stall workers heading to other hosts.
                let robots_url = format!("{}://{}/robots.txt", self.scheme, host);
                let fetched = engine::fetch_page(
                    &self.engine,
                    &robots_url,
                    "original",
                    self.timeout_secs,
                    false,
                    self.user_agent.as_deref(),
                    None,
                    Some(0),
                    self.proxy.as_deref(),
                    None,
                    None,
                );
                let parsed = match fetched {
                    Ok(text)
                        if !text.trim().is_empty() && !text.trim_start().starts_with('<') =>
                    {
                        // Rules are parsed for the same UA the file was
                        // downloaded with.
                        let parse_ua =
                            self.user_agent.as_deref().unwrap_or(USER_AGENT);
                        let rules =
                            texting_robots::Robot::new(parse_ua, text.as_bytes()).ok();
                        let delay = CRAWL_DELAY_RE
                            .captures_iter(&text)
                            .next()
                            .and_then(|c| c[1].parse::<f64>().ok())
                            .map(|s| (s * 1000.0).round() as u64);
                        (rules, delay)
                    }
                    // Missing or non-robots body (404 page, HTML error): allow all.
                    _ => (None, None),
                };
                let cached = Arc::new(parsed);
                self.lock()
                    .entry(host.to_string())
                    .or_insert(cached.clone())
                    .clone()
            }
        };
        let (rules, crawl_delay_ms) = &*cached;
        RobotsVerdict {
            allowed: rules.as_ref().map(|r| r.allowed(path)).unwrap_or(true),
            crawl_delay_ms: *crawl_delay_ms,
        }
    }
}

fn passes_filters(url_str: &str, opts: &CrawlOptions) -> bool {
    if let Some(re) = &opts.exclude {
        if re.is_match(url_str) {
            return false;
        }
    }
    if let Some(re) = &opts.include {
        if !re.is_match(url_str) {
            return false;
        }
    }
    true
}

/// Identity for one engine call: session fields win, CLI flags fill gaps.
struct WorkerIdentity {
    stealth: bool,
    user_agent: Option<String>,
    proxy: Option<String>,
    timezone: Option<String>,
    storage_dir: Option<PathBuf>,
}

fn identity_for(
    sess: Option<crate::sessions::Session>,
    opts: &CrawlOptions,
) -> WorkerIdentity {
    match sess {
        Some(s) => WorkerIdentity {
            stealth: opts.stealth || s.stealth,
            user_agent: s.user_agent.or_else(|| opts.user_agent.clone()),
            proxy: s.proxy.or_else(|| opts.proxy.clone()),
            timezone: s.timezone.or_else(|| opts.timezone.clone()),
            storage_dir: s.storage_dir,
        },
        None => WorkerIdentity {
            stealth: opts.stealth,
            user_agent: opts.user_agent.clone(),
            proxy: opts.proxy.clone(),
            timezone: opts.timezone.clone(),
            storage_dir: None,
        },
    }
}

pub fn run(engine: &PathBuf, start_raw: &str, opts: &CrawlOptions) -> Result<()> {
    let start = url::Url::parse(start_raw).context("start URL does not parse")?;
    if !opts.out_dir.exists() {
        std::fs::create_dir_all(&opts.out_dir)
            .with_context(|| format!("creating {}", opts.out_dir.display()))?;
    }

    let start_normalized = util::normalize_for_visit(start.as_str())
        .context("start URL does not normalize")?;
    let robots = RobotsCache::new(
        engine.clone(),
        opts.timeout_secs,
        opts.ignore_robots,
        start.scheme().to_string(),
        opts.user_agent.clone(),
        opts.proxy.clone(),
    );
    let pacer = HostPacer::new();
    let sessions = opts.sessions.as_ref().map(|p| p.clone());

    // Change tracking: url -> content hash from the previous crawl into
    // this out_dir.
    let hashes_path = opts.out_dir.join("hashes.json");
    let prev_hashes: HashMap<String, u64> = std::fs::read_to_string(&hashes_path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();

    // url -> file name from the previous index.json in this out_dir, so a
    // re-crawl rewrites a changed page in place and keeps pointing an
    // unchanged page at the file that really holds it.
    let prev_files: HashMap<String, String> = if opts.track_changes {
        read_prev_files(&opts.out_dir.join("index.json"))
    } else {
        HashMap::new()
    };

    let mut frontier: VecDeque<(String, usize)> = VecDeque::new();
    frontier.push_back((start_normalized.clone(), 0));
    let mut visited: HashSet<String> = HashSet::from([start_normalized.clone()]);
    let mut pages: Vec<PageRecord> = Vec::new();
    let mut errors: usize = 0;
    let mut hashes: HashMap<String, u64> = prev_hashes.clone();

    while !frontier.is_empty() && pages.len() < opts.limit {
        // The batch never exceeds the remaining limit, so no page is
        // fetched (or written) beyond what index.json will report.
        let room = opts.limit - pages.len();
        let batch_size = opts.concurrency.max(1).min(room);
        let mut batch: Vec<(String, usize)> = Vec::new();
        while !frontier.is_empty() && batch.len() < batch_size {
            if let Some(item) = frontier.pop_front() {
                batch.push(item);
            }
        }
        if batch.is_empty() {
            break;
        }

        let results: Vec<Result<PageResult>> =
            thread::scope(|scope| {
                let handles: Vec<_> = batch
                    .iter()
                    .map(|(url_str, depth)| {
                        let url_str = url_str.clone();
                        let depth = *depth;
                        let start = start.clone();
                        let robots = &robots;
                        let pacer = &pacer;
                        let sessions = &sessions;
                        let opts = &opts;
                        scope.spawn(move || -> Result<PageResult> {
                            let parsed = url::Url::parse(&url_str)?;
                            let verdict = robots.verdict(
                                parsed.host_str().unwrap_or(""),
                                parsed.path(),
                            );
                            if !verdict.allowed {
                                bail!("robots.txt disallows this path");
                            }
                            // Crawl-delay from robots.txt raises the floor;
                            // the politeness flag stays the base.
                            let effective_delay = verdict
                                .crawl_delay_ms
                                .map(|ms| ms.max(opts.delay_ms))
                                .unwrap_or(opts.delay_ms);
                            pacer.wait(parsed.host_str().unwrap_or(""), effective_delay);

                            let ident = identity_for(
                                sessions.as_ref().map(|p| p.next()),
                                opts,
                            );

                            let markdown = match opts.wait_secs {
                                Some(w) => engine::fetch_page(
                                    engine,
                                    &url_str,
                                    "markdown",
                                    opts.timeout_secs,
                                    ident.stealth,
                                    ident.user_agent.as_deref(),
                                    None,
                                    Some(w),
                                    ident.proxy.as_deref(),
                                    ident.timezone.as_deref(),
                                    ident.storage_dir.as_deref(),
                                )?,
                                None => engine::fetch_markdown_auto(
                                    engine,
                                    &url_str,
                                    opts.timeout_secs,
                                    ident.stealth,
                                    ident.user_agent.as_deref(),
                                    None,
                                    ident.proxy.as_deref(),
                                    ident.timezone.as_deref(),
                                    ident.storage_dir.as_deref(),
                                )?,
                            };

                            let cleaned = util::cleanup_markdown(&markdown, &parsed);
                            let hash = util::content_hash(&cleaned);

                            // Optional pagination walker: ask the page for
                            // the next-page link and queue it with priority.
                            let mut next_page: Option<String> = None;
                            if let Some(sel) = &opts.follow {
                                let sel_json =
                                    serde_json::to_string(sel).unwrap_or_default();
                                let js = format!(
                                    "(function(){{var a=document.querySelector({sel_json});return a?(a.href||''):''}})()"
                                );
                                if let Ok(href) = engine::fetch_eval(
                                    engine,
                                    &url_str,
                                    &js,
                                    opts.timeout_secs,
                                    ident.stealth,
                                    ident.user_agent.as_deref(),
                                    ident.proxy.as_deref(),
                                    ident.timezone.as_deref(),
                                ) {
                                    let href = href.trim().to_string();
                                    if href.starts_with("http") {
                                        next_page = Some(href);
                                    }
                                }
                            }

                            let children = util::parse_markdown_links(&cleaned, &parsed)
                                .into_iter()
                                .filter_map(|raw| util::normalize_for_visit(&raw))
                                .filter(|normalized| match url::Url::parse(normalized) {
                                    Ok(child) => {
                                        util::in_scope(&child, &start, opts.entire_domain)
                                    }
                                    Err(_) => false,
                                })
                                .collect();
                            Ok((url_str, depth, cleaned, hash, children, next_page))
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|handle| {
                        handle
                            .join()
                            .map_err(|_| anyhow::anyhow!("worker panicked"))
                            .and_then(|inner| inner)
                    })
                    .collect()
            });

        let mut deferred_follow: Option<String> = None;
        for (index, result) in results.into_iter().enumerate() {
            if pages.len() >= opts.limit {
                break;
            }
            match result {
                Ok((url_str, depth, cleaned, hash, children, next_page)) => {
                    let slug = match url::Url::parse(&url_str) {
                        Ok(parsed) => util::slugify(&parsed),
                        Err(_) => url_str.clone(),
                    };
                    // The previous file for this URL, if it is still there.
                    let prev_file = prev_files
                        .get(&url_str)
                        .filter(|f| opts.out_dir.join(f.as_str()).is_file())
                        .cloned();
                    let unchanged = opts.track_changes
                        && prev_file.is_some()
                        && prev_hashes.get(&url_str).copied() == Some(hash);
                    let file_name = if let Some(prev) = prev_file {
                        if !unchanged {
                            let file_path = opts.out_dir.join(&prev);
                            std::fs::write(&file_path, &cleaned).with_context(|| {
                                format!("writing {}", file_path.display())
                            })?;
                        }
                        prev
                    } else {
                        // claim_path creates the file exclusively: two
                        // workers of one batch can never share a name.
                        let file_path = util::claim_path(&opts.out_dir, &slug, "md")
                            .with_context(|| {
                                format!("claiming a file for {url_str}")
                            })?;
                        std::fs::write(&file_path, &cleaned).with_context(|| {
                            format!("writing {}", file_path.display())
                        })?;
                        file_path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| format!("{slug}.md"))
                    };
                    pages.push(PageRecord {
                        url: url_str.clone(),
                        file: file_name,
                        depth,
                        unchanged,
                    });
                    hashes.insert(url_str.clone(), hash);
                    eprintln!(
                        "[{}/{}{}{}] {}",
                        pages.len(),
                        opts.limit,
                        if depth > 0 {
                            format!(" d{depth}")
                        } else {
                            String::new()
                        },
                        if unchanged { " unchanged" } else { "" },
                        url_str,
                    );
                    if let Some(next_url) = &next_page {
                        deferred_follow = Some(next_url.clone());
                    }
                    let next_depth = depth + 1;
                    if next_depth <= opts.max_depth {
                        for child in children {
                            if visited.insert(child.clone())
                                && passes_filters(&child, opts)
                            {
                                frontier.push_back((child, next_depth));
                            }
                        }
                    }
                }
                Err(e) => {
                    errors += 1;
                    eprintln!(
                        "[skip] {} -> {e}",
                        batch.get(index).map(|(u, _)| u.clone()).unwrap_or_default()
                    );
                }
            }
        }
        // The followed next page goes to the front so it is crawled next.
        if let Some(next_url) = deferred_follow {
            if pages.len() < opts.limit {
                if let Some(norm) = util::normalize_for_visit(&next_url) {
                    if visited.insert(norm.clone()) {
                        frontier.push_front((norm, 1));
                    }
                }
            }
        }
    }

    let unchanged_total = pages.iter().filter(|p| p.unchanged).count();
    let index = CrawlIndex {
        generated_at: chrono_like_timestamp(),
        start: start_normalized.clone(),
        pages,
    };
    let index_path = opts.out_dir.join("index.json");
    std::fs::write(
        &index_path,
        serde_json::to_string_pretty(&index).context("serializing index")?,
    )
    .with_context(|| format!("writing {}", index_path.display()))?;
    std::fs::write(
        &hashes_path,
        serde_json::to_string_pretty(&hashes).context("serializing hashes")?,
    )
    .with_context(|| format!("writing {}", hashes_path.display()))?;

    eprintln!(
        "done: {} pages saved ({} unchanged), {errors} skipped, index at {}",
        index.pages.len(),
        unchanged_total,
        index_path.display()
    );
    if index.pages.is_empty() {
        bail!("nothing was crawled");
    }
    Ok(())
}

/// url -> file from a previous index.json. Only plain file names are kept
/// (no separators, no drive prefix, no `..`), so a tampered index cannot point writes
/// outside the output directory.
fn read_prev_files(index_path: &std::path::Path) -> HashMap<String, String> {
    let Some(index) = std::fs::read_to_string(index_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
    else {
        return HashMap::new();
    };
    index["pages"]
        .as_array()
        .map(|pages| {
            pages
                .iter()
                .filter_map(|p| {
                    let url = p["url"].as_str()?;
                    let file = p["file"].as_str()?;
                    let plain = !file.is_empty()
                        && !file.contains(['/', '\\', ':'])
                        && file != ".."
                        && file != ".";
                    plain.then(|| (url.to_string(), file.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// UTC timestamp without pulling chrono: SystemTime -> seconds -> ISO via a
/// manual civil-from-days conversion (valid for years 1970..9999).
fn chrono_like_timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Howard Hinnant's civil_from_days algorithm.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format!("{year:04}-{month:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prev_files_keep_real_names_and_drop_unsafe_ones() {
        let dir = std::env::temp_dir().join(format!("obscrawl-prev-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let index = dir.join("index.json");
        std::fs::write(
            &index,
            r#"{"pages":[
                {"url":"https://a/x","file":"a-x-2.md"},
                {"url":"https://a/up","file":"../evil.md"},
                {"url":"https://a/win","file":"C:evil.md"},
                {"url":"https://a/dot","file":".."}
            ]}"#,
        )
        .unwrap();
        let files = read_prev_files(&index);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(files.get("https://a/x").map(String::as_str), Some("a-x-2.md"));
        assert_eq!(files.len(), 1, "unsafe names are dropped: {files:?}");
    }

    #[test]
    fn missing_index_means_no_prev_files() {
        assert!(read_prev_files(std::path::Path::new("no/such/index.json")).is_empty());
    }
}
