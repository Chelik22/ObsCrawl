//! `obscrawl fetch` — one URL through the engine, with optional Markdown
//! post-processing.

use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::engine;
use crate::util::cleanup_markdown;

pub struct FetchArgs {
    pub url: String,
    pub format: String,
    pub eval: Option<String>,
    pub timeout_secs: u64,
    pub stealth: bool,
    pub output: Option<PathBuf>,
    pub raw: bool,
}

pub fn run(engine: &PathBuf, args: &FetchArgs) -> Result<()> {
    let valid = ["markdown", "html", "text", "links", "assets", "original"];
    if !valid.contains(&args.format.as_str()) {
        anyhow::bail!(
            "unsupported --format {}. Valid: {}",
            args.format,
            valid.join(", ")
        );
    }

    let mut body = if let Some(eval) = &args.eval {
        engine::fetch_eval(engine, &args.url, eval, args.timeout_secs, args.stealth)?
    } else {
        engine::fetch_dump(engine, &args.url, &args.format, args.timeout_secs, args.stealth)?
    };

    if args.format == "markdown" && !args.raw {
        let base = url::Url::parse(&args.url).context("start URL does not parse")?;
        body = cleanup_markdown(&body, &base);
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
