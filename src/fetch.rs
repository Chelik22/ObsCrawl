//! `obscrawl fetch` — one URL through the engine, with optional Markdown
//! post-processing and automatic main-content detection.

use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::engine;
use crate::util::{cleanup_markdown, extract_emails, extract_social_links, firecrawl_envelope};

pub struct FetchArgs {
    pub url: String,
    pub format: String,
    pub eval: Option<String>,
    pub selector: Option<String>,
    pub main_content: bool,
    pub extract: Option<String>,
    pub user_agent: Option<String>,
    pub proxy: Option<String>,
    pub timezone: Option<String>,
    pub wait_secs: Option<u64>,
    pub timeout_secs: u64,
    pub stealth: bool,
    pub output: Option<PathBuf>,
    pub raw: bool,
}

/// One sync engine eval that scores candidate containers by visible text
/// length and returns the winning selector, or "none" when the best
/// candidate is tiny (JS not rendered yet) or covers ~the whole page
/// (wrapper like body). After picking the largest container it refines
/// downwards: a descendant that still holds most of the text is more
/// specific and preferred. No promises, so this is safe for `--eval`.
pub const MAIN_CONTENT_PROBE_JS: &str = "(function(){var sels=['article','.entry-content','.post-content','.article-content','.article-body','.story-body','#mw-content-text','.mw-parser-output','[role=main]','main','#content','.content','#main','.main','#article','.post','.entry'];var body=document.body?document.body.innerText.length:0;var best=null,bestSel='',len=0;for(var i=0;i<sels.length;i++){var els;try{els=document.querySelectorAll(sels[i])}catch(e){continue}for(var j=0;j<els.length;j++){var t=els[j].innerText||'';if(t.length>len){len=t.length;best=els[j];bestSel=sels[i]}}}if(!best||len<500||len*10<body*9){return 'none'}for(var i=0;i<sels.length;i++){var inner;try{inner=best.querySelectorAll(sels[i])}catch(e){continue}for(var j=0;j<inner.length;j++){var t=(inner[j].innerText||'').length;if(t>=len*0.6&&t<len){best=inner[j];len=t;bestSel=sels[i]}}}return bestSel})()";

const MAIN_CONTENT_CANDIDATES: &[&str] = &[
    "article",
    ".entry-content",
    ".post-content",
    ".article-content",
    ".article-body",
    ".story-body",
    "#mw-content-text",
    ".mw-parser-output",
    "[role=main]",
    "main",
    "#content",
    ".content",
    "#main",
    ".main",
    "#article",
    ".post",
    ".entry",
];

/// Trust the probe output only if it is one of our own candidate selectors.
pub fn pick_main_content_selector(probe: &str) -> Option<String> {
    let s = probe.trim();
    if MAIN_CONTENT_CANDIDATES.contains(&s) {
        Some(s.to_string())
    } else {
        None
    }
}

/// Resolve the effective selector for a dump: an explicit `--selector`
/// wins; with `--main-content` one probe eval finds the biggest text
/// container; otherwise no selector (full page).
fn effective_selector(
    engine: &PathBuf,
    args: &FetchArgs,
    selector: &Option<String>,
) -> Result<Option<String>> {
    if let Some(sel) = selector {
        return Ok(Some(sel.clone()));
    }
    if !args.main_content {
        return Ok(None);
    }
    let probe = engine::fetch_eval(
        engine,
        &args.url,
        MAIN_CONTENT_PROBE_JS,
        args.timeout_secs,
        args.stealth,
        args.user_agent.as_deref(),
        args.proxy.as_deref(),
        args.timezone.as_deref(),
    )?;
    match pick_main_content_selector(probe.trim()) {
        Some(sel) => {
            eprintln!("[fetch] main-content container: {sel}");
            Ok(Some(sel))
        }
        None => {
            eprintln!("[fetch] main-content probe found no article container, using full page");
            Ok(None)
        }
    }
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

    let selector = effective_selector(engine, args, &args.selector)?;

    let mut body = if let Some(eval) = &args.eval {
        engine::fetch_eval(
            engine,
            &args.url,
            eval,
            args.timeout_secs,
            args.stealth,
            args.user_agent.as_deref(),
            args.proxy.as_deref(),
            args.timezone.as_deref(),
        )?
    } else if (args.format == "markdown" || args.format == "firecrawl-json")
        && args.wait_secs.is_none()
    {
        // Default path: fast-first + antibot escalation for thin/block pages.
        engine::fetch_markdown_auto(
            engine,
            &args.url,
            args.timeout_secs,
            args.stealth,
            args.user_agent.as_deref(),
            selector.as_deref(),
            args.proxy.as_deref(),
            args.timezone.as_deref(),
            None,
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
            selector.as_deref(),
            args.wait_secs,
            args.proxy.as_deref(),
            args.timezone.as_deref(),
            None,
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

    if let Some(kind) = &args.extract {
        if kind != "contacts" {
            anyhow::bail!("unsupported --extract {kind}; only 'contacts' is implemented");
        }
        let emails = extract_emails(&body);
        let socials = extract_social_links(&body, &base);
        let payload = serde_json::json!({
            "url": args.url,
            "emails": emails,
            "social_links": socials,
        });
        let text = serde_json::to_string_pretty(&payload).context("serializing contacts")?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_output_maps_to_candidate_selector() {
        assert_eq!(
            pick_main_content_selector("article").as_deref(),
            Some("article")
        );
        assert_eq!(
            pick_main_content_selector("  .entry-content\n").as_deref(),
            Some(".entry-content")
        );
    }

    #[test]
    fn probe_noise_maps_to_none() {
        assert_eq!(pick_main_content_selector("none"), None);
        assert_eq!(pick_main_content_selector(""), None);
        // Not one of our candidates (injected junk from a weird page) is
        // refused instead of being passed to the engine.
        assert_eq!(pick_main_content_selector("body"), None);
        assert_eq!(pick_main_content_selector("\"; drop table\""), None);
    }

    #[test]
    fn probe_js_uses_sync_apis_only() {
        // The engine does not await promises: the probe must not contain
        // await/then, and it must return before any promise chain.
        assert!(!MAIN_CONTENT_PROBE_JS.contains("await"));
        assert!(!MAIN_CONTENT_PROBE_JS.contains(".then("));
        assert!(MAIN_CONTENT_PROBE_JS.contains("querySelectorAll"));
    }
}
