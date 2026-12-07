//! ObsCrawl — Firecrawl-style site crawling on the Obscura engine.
//!
//! One command surface for both worlds: scraping workflows (fetch, scrape,
//! crawl, map) and the engine's native browser features (screenshot, stealth)
//! stay in one list, driven by one binary.

mod act;
mod cdp;
mod crawl;
mod engine;
mod fetch;
mod llms;
mod map;
mod mcp;
mod pack;
mod scrape;
mod sessions;
mod serve;
mod util;

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context as _;
use crate::sessions::SessionPool;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "obscrawl",
    version,
    about = "Firecrawl-style site crawling on the Obscura engine",
    long_about = "ObsCrawl drives the Obscura headless browser (Rust + V8, CDP) to fetch, \
                  scrape, crawl and map websites into clean Markdown — one unified command \
                  list for scraping workflows and the engine's native browser features. \
                  All network traffic goes through the Obscura engine."
)]
struct Cli {
    /// Path to the obscura binary (overrides OBSCURA_BIN and auto-discovery)
    #[arg(long, short = 'e', global = true, value_name = "PATH")]
    engine: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Fetch one URL and print/save a dump (markdown is cleaned up)
    Fetch {
        url: String,
        /// markdown | html | text | links | assets | original
        #[arg(long, default_value = "markdown")]
        format: String,
        /// JavaScript expression to evaluate instead of a dump
        #[arg(long)]
        eval: Option<String>,
        /// CSS selector to narrow the dump to part of the page
        #[arg(long)]
        selector: Option<String>,
        /// Detect the main content container and dump only it
        #[arg(long)]
        main_content: bool,
        /// Extract structured data from the dump (only "contacts" today)
        #[arg(long)]
        extract: Option<String>,
        /// User-Agent header override sent by the engine
        #[arg(long)]
        user_agent: Option<String>,
        /// Proxy URL passed to the engine (http/socks)
        #[arg(long)]
        proxy: Option<String>,
        /// Engine timezone, e.g. Europe/Berlin (OBSCURA_TIMEZONE; works on Linux hosts)
        #[arg(long)]
        timezone: Option<String>,
        /// Fixed post-load settle in seconds (default: adaptive, up to 5 s).
        /// Lower = faster; 0 hands back right after page load.
        #[arg(long)]
        wait: Option<u64>,
        /// Per-page navigation timeout in seconds
        #[arg(long, default_value_t = 45)]
        timeout: u64,
        /// Engine stealth mode (anti-detection; stealth build required)
        #[arg(long)]
        stealth: bool,
        /// Write to a file instead of stdout
        #[arg(long)]
        output: Option<PathBuf>,
        /// Skip Markdown cleanup (keep the engine's raw dump)
        #[arg(long)]
        raw: bool,
    },
    /// Scrape many URLs in parallel (engine workers)
    Scrape {
        #[arg(required = true)]
        urls: Vec<String>,
        #[arg(long, default_value_t = 10)]
        concurrency: usize,
        /// json | text
        #[arg(long, default_value = "json")]
        format: String,
        #[arg(long)]
        eval: Option<String>,
        #[arg(long, default_value_t = 45)]
        timeout: u64,
        #[arg(long)]
        stealth: bool,
        /// User-Agent header override sent by the engine
        #[arg(long)]
        user_agent: Option<String>,
        /// Proxy URL passed to the engine
        #[arg(long)]
        proxy: Option<String>,
        /// Engine timezone, e.g. Europe/Berlin (OBSCURA_TIMEZONE; works on Linux hosts)
        #[arg(long)]
        timezone: Option<String>,
    },
    /// Crawl a site: one Markdown file per page plus index.json
    Crawl {
        url: String,
        /// Stop after this many pages
        #[arg(long, default_value_t = 100)]
        limit: usize,
        /// Maximum link depth from the start URL
        #[arg(long, default_value_t = 3)]
        max_depth: usize,
        #[arg(long, default_value_t = 6)]
        concurrency: usize,
        /// Politeness pause per page, milliseconds
        #[arg(long, default_value_t = 250)]
        delay: u64,
        /// Fixed post-load settle per fetch, seconds. Default: adaptive
        /// (engine returns when the page goes quiet, up to 5 s cap). A fixed
        /// 0-1 trades fidelity for crawl throughput.
        #[arg(long)]
        wait: Option<u64>,
        /// Output directory for pages and index.json
        #[arg(long, default_value = "obscrawl-out")]
        out: PathBuf,
        /// Keep only URLs matching this regex
        #[arg(long)]
        include: Option<String>,
        /// Drop URLs matching this regex
        #[arg(long)]
        exclude: Option<String>,
        /// Follow links anywhere on the start host, not just under the start path
        #[arg(long)]
        entire_domain: bool,
        #[arg(long, default_value_t = 45)]
        timeout: u64,
        #[arg(long)]
        stealth: bool,
        /// User-Agent header override sent by the engine
        #[arg(long)]
        user_agent: Option<String>,
        /// Proxy URL passed to the engine
        #[arg(long)]
        proxy: Option<String>,
        /// Engine timezone, e.g. Europe/Berlin (OBSCURA_TIMEZONE; works on Linux hosts)
        #[arg(long)]
        timezone: Option<String>,
        /// Session pool file: JSON array of worker identities
        /// (proxy/user-agent/timezone/storage_dir/stealth), rotated per page
        #[arg(long)]
        sessions: Option<PathBuf>,
        /// CSS selector of the "next page" link, followed with priority
        #[arg(long)]
        follow: Option<String>,
        /// Skip rewriting pages whose content hash is unchanged from the
        /// previous crawl into the same --out directory
        #[arg(long, default_value_t = true)]
        track_changes: bool,
        /// Crawl without reading robots.txt (you take responsibility)
        #[arg(long)]
        ignore_robots: bool,
    },
    /// List a site's URLs from sitemap.xml and the homepage
    Map {
        url: String,
        #[arg(long, default_value_t = 500)]
        limit: usize,
        /// Keep only URLs containing this text (case-insensitive)
        #[arg(long)]
        search: Option<String>,
        #[arg(long, default_value_t = 30)]
        timeout: u64,
    },
    /// Capture a full-page screenshot
    Screenshot {
        url: String,
        /// Output PNG path
        #[arg(long, short = 'o', default_value = "screenshot.png")]
        output: PathBuf,
        #[arg(long, default_value_t = 45)]
        timeout: u64,
        #[arg(long)]
        stealth: bool,
        /// User-Agent header override sent by the engine
        #[arg(long)]
        user_agent: Option<String>,
        /// Proxy URL passed to the engine
        #[arg(long)]
        proxy: Option<String>,
        /// Engine timezone, e.g. Europe/Berlin (OBSCURA_TIMEZONE; works on Linux hosts)
        #[arg(long)]
        timezone: Option<String>,
    },
    /// Run in-page actions (click/scroll/wait/eval), optionally screenshot
    Act {
        url: String,
        /// Ordered steps: click:<css>, scroll:<px|bottom>, wait:<ms>, eval:<js>
        #[arg(long = "action", value_name = "STEP")]
        actions: Vec<String>,
        /// PNG path to capture the post-action page state
        #[arg(long)]
        screenshot: Option<PathBuf>,
        #[arg(long, default_value_t = 45)]
        timeout: u64,
        #[arg(long)]
        stealth: bool,
        /// User-Agent header override sent by the engine
        #[arg(long)]
        user_agent: Option<String>,
        /// Proxy URL passed to the engine
        #[arg(long)]
        proxy: Option<String>,
        /// Engine timezone, e.g. Europe/Berlin (OBSCURA_TIMEZONE; works on Linux hosts)
        #[arg(long)]
        timezone: Option<String>,
    },
    /// Run as an MCP server over stdio for AI agents
    Mcp,
    /// Local HTTP control API over the same tools (binds 127.0.0.1)
    Serve {
        /// Bind address host (loopback only unless --allow-remote)
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        /// TCP port for the HTTP API
        #[arg(long, default_value_t = 8090)]
        port: u16,
        /// HTTP worker threads
        #[arg(long, default_value_t = 4)]
        workers: usize,
        /// Allow binding a non-loopback host (API has no auth!)
        #[arg(long)]
        allow_remote: bool,
    },
    /// Generate a local llms.txt from a site's map and page summaries
    Llms {
        url: String,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// Output file (default: print to stdout)
        #[arg(long, default_value = "llms.txt")]
        output: PathBuf,
        #[arg(long, default_value_t = 45)]
        timeout: u64,
        #[arg(long)]
        stealth: bool,
        #[arg(long)]
        user_agent: Option<String>,
        #[arg(long)]
        proxy: Option<String>,
        #[arg(long)]
        timezone: Option<String>,
    },
    /// Pack a crawl output directory into a single zip archive
    Pack {
        /// Crawl output directory (contains *.md and index.json)
        dir: PathBuf,
        /// Output zip path (default: obscrawl-pack.zip)
        #[arg(long, default_value = "obscrawl-pack.zip")]
        out: PathBuf,
    },
    /// Render a page to PDF through a live engine session (CDP)
    Pdf {
        url: String,
        /// Output PDF path
        #[arg(long, short = 'o', default_value = "page.pdf")]
        output: PathBuf,
        /// Navigation timeout in seconds
        #[arg(long, default_value_t = 45)]
        timeout: u64,
        #[arg(long)]
        stealth: bool,
        /// User-Agent header override sent by the engine
        #[arg(long)]
        user_agent: Option<String>,
        /// Proxy URL passed to the engine
        #[arg(long)]
        proxy: Option<String>,
        /// Engine timezone, e.g. Europe/Berlin (OBSCURA_TIMEZONE; works on Linux hosts)
        #[arg(long)]
        timezone: Option<String>,
    },
    /// Report where the engine is and whether it answers
    Doctor,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let engine = engine::resolve_engine(cli.engine.as_deref())?;

    match cli.command {
        Commands::Fetch {
            url,
            format,
            eval,
            selector,
            main_content,
            extract,
            user_agent,
            proxy,
            timezone,
            wait,
            timeout,
            stealth,
            output,
            raw,
        } => fetch::run(
            &engine,
            &fetch::FetchArgs {
                url,
                format,
                eval,
                selector,
                main_content,
                extract,
                user_agent,
                proxy,
                timezone,
                wait_secs: wait,
                timeout_secs: timeout,
                stealth,
                output,
                raw,
            },
        ),
        Commands::Scrape {
            urls,
            concurrency,
            format,
            eval,
            timeout,
            stealth,
            user_agent,
            proxy,
            timezone,
        } => scrape::run(
            &engine,
            &scrape::ScrapeArgs {
                urls,
                concurrency,
                format,
                eval,
                timeout_secs: timeout,
                stealth,
                user_agent,
                proxy,
                timezone,
            },
        ),
        Commands::Crawl {
            url,
            limit,
            max_depth,
            concurrency,
            delay,
            wait,
            out,
            include,
            exclude,
            entire_domain,
            timeout,
            stealth,
            user_agent,
            proxy,
            timezone,
            sessions,
            follow,
            track_changes,
            ignore_robots,
        } => {
            let include = include
                .map(|pattern| {
                    regex::Regex::new(&pattern)
                        .map_err(|e| anyhow::anyhow!("bad --include regex: {e}"))
                })
                .transpose()?;
            let exclude = exclude
                .map(|pattern| {
                    regex::Regex::new(&pattern)
                        .map_err(|e| anyhow::anyhow!("bad --exclude regex: {e}"))
                })
                .transpose()?;
            let sessions = sessions
                .map(|p| {
                    let pool = crate::sessions::load_sessions(&p)?;
                    Ok::<_, anyhow::Error>(Arc::new(SessionPool::new(pool)))
                })
                .transpose()?;
            crawl::run(
                &engine,
                &url,
                &crawl::CrawlOptions {
                    limit,
                    max_depth,
                    concurrency,
                    delay_ms: delay,
                    include,
                    exclude,
                    entire_domain,
                    stealth,
                    timeout_secs: timeout,
                    ignore_robots,
                    user_agent,
                    proxy,
                    timezone,
                    sessions,
                    follow,
                    track_changes,
                    wait_secs: wait,
                    out_dir: out,
                },
            )
        }
        Commands::Map {
            url,
            limit,
            search,
            timeout,
        } => map::run(
            &engine,
            &map::MapArgs {
                url,
                limit,
                search,
                timeout_secs: timeout,
            },
        ),
        Commands::Llms {
            url,
            limit,
            output,
            timeout,
            stealth,
            user_agent,
            proxy,
            timezone,
        } => llms::run(
            &engine,
            &llms::LlmsArgs {
                url,
                limit,
                output: Some(output),
                timeout_secs: timeout,
                stealth,
                user_agent,
                proxy,
                timezone,
            },
        ),
        Commands::Pack { dir, out } => pack::run(&pack::PackArgs {
            dir,
            out,
        }),
        Commands::Screenshot {
            url,
            output,
            timeout,
            stealth,
            user_agent,
            proxy,
            timezone,
        } => {
            let envelope = engine::screenshot(
                &engine,
                &url,
                &output,
                timeout,
                stealth,
                user_agent.as_deref(),
                proxy.as_deref(),
                timezone.as_deref(),
            )?;
            if !envelope.trim().is_empty() {
                println!("{envelope}");
            }
            eprintln!("saved {}", output.display());
            Ok(())
        }
        Commands::Pdf {
            url,
            output,
            timeout,
            stealth,
            user_agent,
            proxy,
            timezone,
        } => {
            let (bytes, pages) = cdp::pdf_via_cdp(
                &engine,
                &url,
                timeout,
                stealth,
                user_agent.as_deref(),
                proxy.as_deref(),
            )
            .map_err(anyhow::Error::msg)?;
            std::fs::write(&output, &bytes)
                .with_context(|| format!("writing {}", output.display()))?;
            eprintln!(
                "saved {} ({} bytes{})",
                output.display(),
                bytes.len(),
                pages.map(|p| format!(", {p} pages")).unwrap_or_default()
            );
            Ok(())
        }
        Commands::Act {
            url,
            actions,
            screenshot,
            timeout,
            stealth,
            user_agent,
            proxy,
            timezone,
        } => act::run(
            &engine,
            &act::ActArgs {
                url,
                actions,
                screenshot,
                timeout_secs: timeout,
                stealth,
                user_agent,
                proxy,
                timezone,
            },
        ),
        Commands::Mcp => mcp::run(),
        Commands::Serve {
            host,
            port,
            workers,
            allow_remote,
        } => serve::run(&serve::ServeArgs {
            host,
            port,
            workers,
            allow_remote,
        }),
        Commands::Pdf {
            url,
            output,
            timeout,
            stealth,
            user_agent,
            proxy,
            timezone,
        } => {
            let (bytes, pages) = cdp::pdf_via_cdp(
                &engine,
                &url,
                timeout,
                stealth,
                user_agent.as_deref(),
                proxy.as_deref(),
            )?;
            std::fs::write(&output, &bytes)
                .with_context(|| format!("writing {}", output.display()))?;
            eprintln!(
                "saved {} ({} bytes{})",
                output.display(),
                bytes.len(),
                pages.map(|p| format!(", {p} pages")).unwrap_or_default()
            );
            Ok(())
        }
        Commands::Doctor => {
            println!("engine: {}", engine.display());
            println!("version: {}", engine::engine_version(&engine));
            println!("OBSCURA_BIN: {}", std::env::var("OBSCURA_BIN").unwrap_or_else(|_| "(unset)".into()));
            Ok(())
        }
    }
}
