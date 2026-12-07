//! `obscrawl fetch` — one URL through the engine, with optional Markdown
//! post-processing.

use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::engine;
use crate::util::{cleanup_markdown, firecrawl_envelope};

pub struct FetchArgs {
    pub url: String,
    pub format: String,
    pub eval: Option<String>,
    pub selector: Option<String>,
    pub user_agent: Option<String>,
    pub wait_secs: Option<u64>,
    pub timeout_secs: u64,
    pub stealth: bool,
    pub output: Option<PathBuf>,
    pub raw: bool,
}

pub fn run(engine: &PathBuf, args: &FetchArgs) -> Result<()> {
    let valid = [
        "markdown",
        "html",
        "text",
        "links",
        "assets",
        "original",
        "firecrawl-json",
    ];
    if !valid.contains(&args.format.as_str()) {
        anyhow::bail!(
            "unsupported --format {}. Valid: {}",
            args.format,
            valid.join(", ")
        );
    }
    if args.format == "firecrawl-json" && args.eval.is_some() {
        anyhow::bail!("firecrawl-json works with dumps only, not with --eval");
    }

    let mut body = if let Some(eval) = &args.eval {
        engine::fetch_eval(
            engine,
            &args.url,
            eval,
            args.timeout_secs,
            args.stealth,
            args.user_agent.as_deref(),
        )?
    } else if (args.format == "markdown" || args.format == "firecrawl-json")
        && args.wait_secs.is_none()
    {
        // Default path: fast-first with the safe re-request for thin dumps.
        engine::fetch_markdown_auto(
            engine,
            &args.url,
            args.timeout_secs,
            args.stealth,
            args.user_agent.as_deref(),
            args.selector.as_deref(),
        )?
    } else {
        engine::fetch_page(
            engine,
            &args.url,
            if args.format == "firecrawl-json" {
                "markdown"
            } else {
                &args.format
            },
            args.timeout_secs,
            args.stealth,
            args.user_agent.as_deref(),
            args.selector.as_deref(),
            args.wait_secs,
        )?
    };

    let base = url::Url::parse(&args.url).context("start URL does not parse")?;
    if (args.format == "markdown" || args.format == "firecrawl-json") && !args.raw {
        body = cleanup_markdown(&body, &base);
    }

    if args.format == "firecrawl-json" {
        let envelope = firecrawl_envelope(&args.url, &body);
        let text = serde_json::to_string_pretty(&envelope).context("serializing envelope")?;
        match &args.output {
            Some(path) => {
                std::fs::write(path, text.as_bytes())
                    .with_context(|| format!("writing {}", path.display()))?;
                eprintln!("saved {}", path.display());
            }
            None => println!("{text}"),
        }
        return Ok(());
    }

    match &args.output {
        Some(path) => {
            std::fs::write(path, &body).with_context(|| format!("writing {}", path.display()))?;
            eprintln!("saved {}", path.display());
        }
        None => print!("{body}"),
    }
    Ok(())
}
