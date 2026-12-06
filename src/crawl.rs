//! `obscrawl crawl` — breadth-first site traversal on top of engine fetches.
//!
//! One Markdown dump per page: content and the link frontier come from the
//! same dump (links are extracted from the cleaned Markdown, where they are
//! already absolute). One engine spawn per page, depth-limited frontier,
//! robots.txt compliance, per-host politeness.
//! Scope semantics mirror firecrawl-local: stay under the start path by
//! default, widen to the whole host with `--entire-domain`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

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
    /// Fixed post-load settle per fetch, seconds. `None` = engine's adaptive
    /// settle (returns when the page goes quiet, capped at 5 s) — the safe
    /// default; a fixed value trades patience for crawl throughput.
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
    delay: Duration,
}

/// robots.txt per host, loaded through the engine like any page.
/// The parsed robot stays cached; per-URL allowance is asked from it.
struct RobotsCache {
    engine: PathBuf,
    timeout_secs: u64,
    ignore: bool,
    cache: Mutex<HashMap<String, Option<texting_robots::Robot>>>,
}

const USER_AGENT: &str = "ObsCrawl";

impl RobotsCache {
    fn new(engine: PathBuf, timeout_secs: u64, ignore: bool) -> Self {
        Self {
            engine,
            timeout_secs,
            ignore,
            cache: Mutex::new(HashMap::new()),
        }
    }

    fn verdict(&self, host: &str, path: &str) -> RobotsVerdict {
        if self.ignore {
            return RobotsVerdict {
                allowed: true,
                delay: Duration::ZERO,
            };
        }
        let mut cache = self.cache.lock().expect("robots cache lock");
        let robot = cache.entry(host.to_string()).or_insert_with(|| {
            let robots_url = format!("https://{host}/robots.txt");
            match engine::fetch_original(&self.engine, &robots_url, self.timeout_secs) {
                Ok(text)
                    if !text.trim().is_empty() && !text.trim_start().starts_with('<') =>
                {
                    texting_robots::Robot::new(USER_AGENT, text.as_bytes()).ok()
                }
                // Missing or non-robots body (404 page, HTML error): allow all.
                _ => None,
            }
        });
        match robot {
            // texting_robots 0.2 exposes no crawl-delay accessor; politeness
            // comes from ObsCrawl's own --delay flag.
            Some(robot) => RobotsVerdict {
                allowed: robot.allowed(path),
                delay: Duration::ZERO,
            },
            None => RobotsVerdict {
                allowed: true,
                delay: Duration::ZERO,
            },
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

pub fn run(engine: &PathBuf, start_raw: &str, opts: &CrawlOptions) -> Result<()> {
    let start = url::Url::parse(start_raw).context("start URL does not parse")?;
    if !opts.out_dir.exists() {
        std::fs::create_dir_all(&opts.out_dir)
            .with_context(|| format!("creating {}", opts.out_dir.display()))?;
    }

    let start_normalized = util::normalize_for_visit(start.as_str())
        .context("start URL does not normalize")?;
    let robots = RobotsCache::new(engine.clone(), opts.timeout_secs, opts.ignore_robots);

    let mut frontier: VecDeque<(String, usize)> = VecDeque::new();
    frontier.push_back((start_normalized.clone(), 0));
    let mut visited: HashSet<String> = HashSet::from([start_normalized.clone()]);
    let mut pages: Vec<PageRecord> = Vec::new();
    let mut errors: usize = 0;
    let saved_files: Mutex<Vec<PageRecord>> = Mutex::new(Vec::new());

    while !frontier.is_empty() && pages.len() < opts.limit {
        // Take a batch from the frontier (all at depth d or the next mixed few).
        let mut batch: Vec<(String, usize)> = Vec::new();
        while !frontier.is_empty() && batch.len() < opts.concurrency.max(1) {
            if let Some(item) = frontier.pop_front() {
                batch.push(item);
            }
        }
        if batch.is_empty() {
            break;
        }

        let results: Vec<Result<(PageRecord, Vec<String>)>> = thread::scope(|scope| {
            let handles: Vec<_> = batch
                .iter()
                .map(|(url_str, depth)| {
                    let url_str = url_str.clone();
                    let depth = *depth;
                    let start = start.clone();
                    let robots = &robots;
                    let opts = &opts;
                    let engine = engine;
                    scope.spawn(move || -> Result<(PageRecord, Vec<String>)> {
                        let parsed = url::Url::parse(&url_str)?;
                        let verdict = robots.verdict(
                            parsed.host_str().unwrap_or(""),
                            parsed.path(),
                        );
                        if !verdict.allowed {
                            bail!("robots.txt disallows this path");
                        }
                        if !verdict.delay.is_zero() {
                            thread::sleep(verdict.delay);
                        } else if opts.delay_ms > 0 {
                            thread::sleep(Duration::from_millis(opts.delay_ms));
                        }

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
                            )?,
                            None => engine::fetch_markdown_auto(
                                engine,
                                &url_str,
                                opts.timeout_secs,
                                opts.stealth,
                                opts.user_agent.as_deref(),
                                None,
                            )?,
                        };

                        let cleaned = util::cleanup_markdown(&markdown, &parsed);
                        let slug = util::slugify(&parsed);
                        let file_path = util::unique_path(&opts.out_dir, &slug, "md");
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
                        let children = util::parse_markdown_links(&cleaned, &parsed)
                            .into_iter()
                            .filter_map(|raw| util::normalize_for_visit(&raw))
                            .filter(|normalized| match url::Url::parse(normalized) {
                                Ok(child) => util::in_scope(&child, &start, opts.entire_domain),
                                Err(_) => false,
                            })
                            .collect();
                        Ok((record, children))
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
            match result {
                Ok((record, children)) => {
                    pages.push(record.clone());
                    saved_files.lock().expect("files lock").push(record.clone());
                    eprintln!(
                        "[{}/{}{}] {}",
                        pages.len(),
                        opts.limit,
                        if record.depth > 0 {
                            format!(" d{}", record.depth)
                        } else {
                            String::new()
                        },
                        record.url,
                    );
                    if pages.len() >= opts.limit {
                        break;
                    }
                    let next_depth = record.depth + 1;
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
        pages: saved_files.into_inner().expect("files lock"),
    };
    let index_path = opts.out_dir.join("index.json");
    std::fs::write(
        &index_path,
        serde_json::to_string_pretty(&index).context("serializing index")?,
    )
    .with_context(|| format!("writing {}", index_path.display()))?;

    eprintln!(
        "done: {} pages saved, {errors} skipped, index at {}",
        pages.len(),
        index_path.display()
    );
    if pages.is_empty() {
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
