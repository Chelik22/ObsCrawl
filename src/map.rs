//! `obscrawl map` — discover URLs from sitemap.xml (with sitemap index
//! support) plus homepage links, deduplicated in discovery order.

use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::engine;
use crate::util::{parse_links, parse_sitemap_locs};

const MAX_SITEMAP_INDEX_CHILDREN: usize = 10;

pub struct MapArgs {
    pub url: String,
    pub limit: usize,
    pub search: Option<String>,
    pub timeout_secs: u64,
}

pub fn run(engine: &PathBuf, args: &MapArgs) -> Result<()> {
    let urls = collect(engine, args)?;
    for u in urls {
        println!("{u}");
    }
    Ok(())
}

pub fn collect(engine: &PathBuf, args: &MapArgs) -> Result<Vec<String>> {
    let base = url::Url::parse(&args.url).context("URL does not parse")?;
    let mut urls: Vec<String> = Vec::new();

    // 1. Sitemap first: it is the site's own inventory.
    let sitemap_url = base.join("sitemap.xml").context("joining sitemap.xml")?;
    if let Ok(body) = engine::fetch_original(engine, sitemap_url.as_str(), args.timeout_secs) {
        let body = body.trim();
        if !body.is_empty() && (body.contains("<urlset") || body.contains("<sitemapindex")) {
            let mut locs = parse_sitemap_locs(body);
            if body.contains("<sitemapindex") {
                let mut children: Vec<String> = locs.drain(..).take(MAX_SITEMAP_INDEX_CHILDREN).collect();
                for child in children.drain(..) {
                    if let Ok(child_body) =
                        engine::fetch_original(engine, &child, args.timeout_secs)
                    {
                        locs.extend(parse_sitemap_locs(&child_body));
                    }
                }
            }
            urls.extend(locs);
        }
    }

    // 2. Homepage links — catches pages the sitemap forgot.
    if let Ok(links) = engine::fetch_dump(engine, base.as_str(), "links", args.timeout_secs, false) {
        urls.extend(parse_links(&links, &base));
    }

    // Deduplicate preserving discovery order.
    let mut seen = std::collections::HashSet::new();
    urls.retain(|u| seen.insert(u.clone()));

    if let Some(search) = &args.search {
        let needle = search.to_lowercase();
        urls.retain(|u| u.to_lowercase().contains(&needle));
    }
    urls.truncate(args.limit.max(1));
    Ok(urls)
}
