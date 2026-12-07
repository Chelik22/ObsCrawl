//! `obscrawl crawl` — breadth-first site traversal on top of engine fetches.
//!
//! One Markdown dump per page: content and the link frontier come from the
//! same dump (links are extracted from the cleaned Markdown, where they are
//! already absolute). One engine spawn per page, depth-limited frontier,
//! robots.txt compliance, real per-host pacing.
//! Scope semantics mirror firecrawl-local: stay under the start path by
//! default, widen to the whole host with `--entire-domain`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde::Serialize;

use crate::engine;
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
}

#[derive(Serialize)]
struct CrawlIndex {
    generated_at: String,
    start: String,
    pages: Vec<PageRecord>,
}

struct RobotsVerdict {
    allowed: bool,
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

/// robots.txt per host, loaded through the engine like any page.
/// The parsed robot stays cached; per-URL allowance is asked from it.
struct RobotsCache {
    engine: PathBuf,
    timeout_secs: u64,
    ignore: bool,
    scheme: String,
    user_agent: Option<String>,
    proxy: Option<String>,
    cache: Mutex<HashMap<String, Arc<Option<texting_robots::Robot>>>>,
}

const USER_AGENT: &str = "ObsCrawl";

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

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Arc<Option<texting_robots::Robot>>>> {
        // A poisoned lock still holds valid scheduling data; recover instead
        // of cascading a panic through every worker.
        self.cache.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn verdict(&self, host: &str, path: &str) -> RobotsVerdict {
        if self.ignore {
            return RobotsVerdict { allowed: true };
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
                );
                let robot = match fetched {
                    Ok(text)
                        if !text.trim().is_empty() && !text.trim_start().starts_with('<') =>
                    {
                        // Rules are parsed for the same UA the file was
                        // downloaded with.
                        let parse_ua =
                            self.user_agent.as_deref().unwrap_or(USER_AGENT);
                        texting_robots::Robot::new(parse_ua, text.as_bytes()).ok()
                    }
                    // Missing or non-robots body (404 page, HTML error): allow all.
                    _ => None,
                };
                let cached = Arc::new(robot);
                self.lock()
                    .entry(host.to_string())
                    .or_insert(cached.clone())
                    .clone()
            }
        };
        let allowed = match cached.as_ref() {
            Some(r) => r.allowed(path),
            None => true,
        };
        RobotsVerdict { allowed }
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

    let mut frontier: VecDeque<(String, usize)> = VecDeque::new();
    frontier.push_back((start_normalized.clone(), 0));
    let mut visited: HashSet<String> = HashSet::from([start_normalized.clone()]);
    let mut pages: Vec<PageRecord> = Vec::new();
    let mut errors: usize = 0;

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

        let results: Vec<Result<(String, usize, String, Vec<String>)>> = thread::scope(|scope| {
            let handles: Vec<_> = batch
                .iter()
                .map(|(url_str, depth)| {
                    let url_str = url_str.clone();
                    let depth = *depth;
                    let start = start.clone();
                    let robots = &robots;
                    let pacer = &pacer;
                    let opts = &opts;
                    let engine = engine;
                    scope.spawn(move || -> Result<(String, usize, String, Vec<String>)> {
                        let parsed = url::Url::parse(&url_str)?;
                        let verdict = robots.verdict(
                            parsed.host_str().unwrap_or(""),
                            parsed.path(),
                        );
                        if !verdict.allowed {
                            bail!("robots.txt disallows this path");
                        }
                        pacer.wait(parsed.host_str().unwrap_or(""), opts.delay_ms);

                        let markdown = match opts.wait_secs {
                            Some(w) => engine::fetch_page(
                                engine,
                                &url_str,
                                "markdown",
                                opts.timeout_secs,
                                opts.stealth,
                                opts.user_agent.as_deref(),
                                None,
                                Some(w),
                                opts.proxy.as_deref(),
                                opts.timezone.as_deref(),
                            )?,
                            None => engine::fetch_markdown_auto(
                                engine,
                                &url_str,
                                opts.timeout_secs,
                                opts.stealth,
                                opts.user_agent.as_deref(),
                                None,
                                opts.proxy.as_deref(),
                                opts.timezone.as_deref(),
                            )?,
                        };

                        let cleaned = util::cleanup_markdown(&markdown, &parsed);
                        let children = util::parse_markdown_links(&cleaned, &parsed)
                            .into_iter()
                            .filter_map(|raw| util::normalize_for_visit(&raw))
                            .filter(|normalized| match url::Url::parse(normalized) {
                                Ok(child) => util::in_scope(&child, &start, opts.entire_domain),
                                Err(_) => false,
                            })
                            .collect();
                        Ok((url_str, depth, cleaned, children))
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

        for (index, result) in results.into_iter().enumerate() {
            if pages.len() >= opts.limit {
                break;
            }
            match result {
                Ok((url_str, depth, cleaned, children)) => {
                    let slug = match url::Url::parse(&url_str) {
                        Ok(parsed) => util::slugify(&parsed),
                        Err(_) => url_str.clone(),
                    };
                    // claim_path creates the file exclusively: two workers of
                    // one batch can never end up with the same name.
                    let file_path = util::claim_path(&opts.out_dir, &slug, "md")
                        .with_context(|| format!("claiming a file for {url_str}"))?;
                    std::fs::write(&file_path, &cleaned)
                        .with_context(|| format!("writing {}", file_path.display()))?;
                    let record = PageRecord {
                        url: url_str.clone(),
                        file: file_path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default(),
                        depth,
                    };
                    pages.push(record);
                    eprintln!(
                        "[{}/{}{}] {}",
                        pages.len(),
                        opts.limit,
                        if depth > 0 {
                            format!(" d{depth}")
                        } else {
                            String::new()
                        },
                        url_str,
                    );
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
    }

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

    eprintln!(
        "done: {} pages saved, {errors} skipped, index at {}",
        index.pages.len(),
        index_path.display()
    );
    if index.pages.is_empty() {
        bail!("nothing was crawled");
    }
    Ok(())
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
