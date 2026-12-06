//! `obscrawl scrape` — parallel multi-URL passthrough to `obscura scrape`.
//!
//! The engine owns worker processes and concurrency safety; this command only
//! normalizes flags and inherits stdio so progress stays live.

use std::path::PathBuf;
use std::process::Command;

use anyhow::Result;

pub struct ScrapeArgs {
    pub urls: Vec<String>,
    pub concurrency: usize,
    pub format: String,
    pub eval: Option<String>,
    pub timeout_secs: u64,
    pub stealth: bool,
    pub user_agent: Option<String>,
}

pub fn run(engine: &PathBuf, args: &ScrapeArgs) -> Result<()> {
    if args.urls.is_empty() {
        anyhow::bail!("scrape needs at least one URL");
    }
    let mut cmd = Command::new(engine);
    if let Some(ua) = &args.user_agent {
        // Global engine flag, so it goes before the subcommand.
        cmd.arg("--user-agent").arg(ua);
    }
    cmd.arg("scrape").args(&args.urls);
    cmd.args([
        "--concurrency",
        &args.concurrency.max(1).to_string(),
        "--format",
        &args.format,
        "--timeout",
        &args.timeout_secs.max(1).to_string(),
        "--quiet",
    ]);
    if let Some(eval) = &args.eval {
        cmd.args(["--eval", eval]);
    }
    if args.stealth {
        cmd.arg("--stealth");
    }
    let status = cmd.status().map_err(|e| anyhow::anyhow!("spawn failed: {e}"))?;
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}
