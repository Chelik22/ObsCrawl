//! `obscrawl search` — keyless web search through the Obscura engine.
//!
//! Backend: the DuckDuckGo HTML endpoint (html.duckduckgo.com/html), with a
//! fallback to the "lite" endpoint. Both are plain HTML, fetched as
//! `original` dumps through the engine like any other page, then parsed
//! here. No API keys, no accounts: the price is that result markup can
//! change under us, which is why parsing is defensive (fewer results than
//! expected is reported, never guessed).

use std::path::PathBuf;
use std::sync::LazyLock;

use anyhow::{bail, Context, Result};
use regex::Regex;

use crate::engine;

#[derive(Clone)]
pub struct SearchArgs {
    pub query: String,
    /// Backend: "wikipedia" (reliable, keyless) or "ddg" (general web,
    /// best-effort: DDG's bot detection may throttle the fingerprint).
    pub backend: Option<String>,
    pub site: Option<String>,
    pub limit: usize,
    pub json: bool,
    pub timeout_secs: u64,
    pub stealth: bool,
    pub user_agent: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SearchHit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

static RESULT_ANCHOR_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"class="result__a"[^>]*href="([^"]+)"[^>]*>(?s)(.*?)</a>"#).expect("static regex")
});
static SNIPPET_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"class="result__snippet"[^>]*>(?s)(.*?)</a>"#).expect("static regex")
});
static LITE_ANCHOR_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<a\b([^>]*)>(?s)(.*?)</a>"#).expect("static regex")
});
static LITE_HREF_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"href="([^"]+)""#).expect("static regex")
});
static TAG_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").expect("static regex"));

/// Minimal percent-decoding for redirect targets (`uddg=` parameters).
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if let Some(hex) = bytes.get(i + 1..i + 3) {
                if let Ok(v) = u8::from_str_radix(&String::from_utf8_lossy(hex), 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Minimal percent-encoding for query values.
fn percent_encode_query(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        let c = b as char;
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') {
            out.push(c);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn unescape_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

fn strip_tags(s: &str) -> String {
    TAG_RE.replace_all(s, "").to_string()
}

fn clean(s: &str) -> String {
    unescape_entities(&strip_tags(s)).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// DDG wraps result URLs in a redirect (`/l/?uddg=<encoded>&rut=...`);
/// unwrap it, pass plain URLs through.
fn resolve_result_href(href: &str) -> String {
    let href = if let Some(rest) = href.strip_prefix("//") {
        format!("https://{rest}")
    } else {
        href.to_string()
    };
    if let Some(pos) = href.find("uddg=") {
        let enc = &href[pos + "uddg=".len()..];
        let enc = enc.split('&').next().unwrap_or(enc);
        return percent_decode(enc);
    }
    href
}

fn parse_html_results(html: &str, limit: usize) -> Vec<SearchHit> {
    // Snippets follow their anchors in document order; pair them by index.
    let snippets: Vec<String> = SNIPPET_RE
        .captures_iter(html)
        .map(|c| clean(c.get(1).map(|m| m.as_str()).unwrap_or("")))
        .collect();
    let mut hits = Vec::new();
    for (i, cap) in RESULT_ANCHOR_RE.captures_iter(html).enumerate() {
        let title = clean(&cap.get(2).map(|m| m.as_str()).unwrap_or(""));
        let url = resolve_result_href(cap.get(1).map(|m| m.as_str()).unwrap_or(""));
        if url.contains("duckduckgo.com") || title.is_empty() {
            continue;
        }
        hits.push(SearchHit {
            title,
            url,
            snippet: snippets.get(i).cloned().unwrap_or_default(),
        });
        if hits.len() >= limit {
            return hits;
        }
    }
    hits
}

fn parse_lite_results(html: &str, limit: usize) -> Vec<SearchHit> {
    let mut hits = Vec::new();
    for cap in LITE_ANCHOR_RE.captures_iter(html) {
        let attrs = cap.get(1).map(|m| m.as_str()).unwrap_or("");
        if !attrs.contains("result-link") {
            continue;
        }
        let url = match LITE_HREF_RE.captures(attrs) {
            Some(h) => resolve_result_href(h.get(1).map(|m| m.as_str()).unwrap_or("")),
            None => continue,
        };
        if url.contains("duckduckgo.com") {
            continue;
        }
        hits.push(SearchHit {
            title: clean(&cap.get(2).map(|m| m.as_str()).unwrap_or("")),
            url,
            snippet: String::new(),
        });
        if hits.len() >= limit {
            return hits;
        }
    }
    hits
}

fn build_query(query: &str, site: &Option<String>) -> String {
    match site {
        Some(domain) => format!("{query} site:{domain}"),
        None => query.to_string(),
    }
}

fn fetch_page(engine: &PathBuf, url: &str, args: &SearchArgs) -> Result<String> {
    engine::fetch_page(
        engine,
        url,
        "original",
        args.timeout_secs,
        args.stealth,
        args.user_agent.as_deref(),
        None,
        Some(0),
    )
}

pub fn run(engine: &PathBuf, args: &SearchArgs) -> Result<()> {
    let hits = collect(engine, args)?;
    if args.json {
        let arr: Vec<serde_json::Value> = hits
            .iter()
            .map(|h| {
                serde_json::json!({
                    "title": h.title,
                    "url": h.url,
                    "snippet": h.snippet,
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&arr)?);
        return Ok(());
    }
    if hits.is_empty() {
        bail!(
            "no results parsed; search-engine markup may have changed or the \
             request was rate-limited — try again or narrow the query"
        );
    }
    for (i, h) in hits.iter().enumerate() {
        println!("{}. {}", i + 1, h.title);
        println!("   {}", h.url);
        if !h.snippet.is_empty() {
            println!("   {}", h.snippet);
        }
    }
    Ok(())
}

pub fn collect(engine: &PathBuf, args: &SearchArgs) -> Result<Vec<SearchHit>> {
    let query = build_query(&args.query, &args.site);
    if query.trim().is_empty() {
        bail!("search: empty query");
    }
    let q = percent_encode_query(&query);
    let backend = args
        .backend
        .as_deref()
        .unwrap_or("wikipedia")
        .to_ascii_lowercase();

    let mut hits = match backend.as_str() {
        "wikipedia" => search_wikipedia(engine, args, &q)?,
        "ddg" => {
            // DDG's bot detection keys on the fingerprint: stealth always on.
            let ddg_args = SearchArgs {
                stealth: true,
                ..args.clone()
            };
            let primary =
                fetch_page(engine, &format!("https://html.duckduckgo.com/html/?q={q}"), &ddg_args)?;
            let hits = parse_html_results(&primary, args.limit);
            if !hits.is_empty() {
                hits
            } else {
                let fallback =
                    fetch_page(engine, &format!("https://lite.duckduckgo.com/lite/?q={q}"), &ddg_args)?;
                parse_lite_results(&fallback, args.limit)
            }
        }
        other => bail!("unknown search backend '{other}': use wikipedia or ddg"),
    };

    if let Some(site) = &args.site {
        let needle = site.to_lowercase();
        hits.retain(|h| h.url.to_lowercase().contains(&needle));
    }
    if hits.is_empty() {
        bail!(
            "no results parsed; the backend may have throttled the request or \
             the markup changed — try another --backend or narrow the query"
        );
    }
    Ok(hits)
}

/// Wikipedia search API (keyless): parse `query.search` entries into hits.
fn search_wikipedia(engine: &PathBuf, args: &SearchArgs, encoded_query: &str) -> Result<Vec<SearchHit>> {
    let url = format!(
        "https://en.wikipedia.org/w/api.php?action=query&list=search&format=json&srlimit={}&srsearch={encoded_query}",
        args.limit.max(1)
    );
    let body = fetch_page(engine, &url, args)?;
    Ok(parse_wiki_results(&body, args.limit))
}

fn parse_wiki_results(body: &str, limit: usize) -> Vec<SearchHit> {
    let mut hits = Vec::new();
    let parsed: serde_json::Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return hits,
    };
    if let Some(items) = parsed.pointer("/query/search").and_then(serde_json::Value::as_array) {
        for item in items {
            let title = item["title"].as_str().unwrap_or("").to_string();
            if title.is_empty() {
                continue;
            }
            let snippet = clean(item["snippet"].as_str().unwrap_or(""));
            let url = format!(
                "https://en.wikipedia.org/wiki/{}",
                percent_encode_query(&title.replace(' ', "_"))
            );
            hits.push(SearchHit { title, url, snippet });
            if hits.len() >= limit {
                break;
            }
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r##"
    <div class="result">
      <a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Fa&amp;rut=zz">Example A &amp; more</a>
      <a class="result__snippet" href="#">The <b>snippet</b> for A.</a>
    </div>
    <div class="result">
      <a rel="nofollow" class="result__a" href="https://direct.example.com/b">Direct B</a>
      <a class="result__snippet" href="#">Snippet B</a>
    </div>
    "##;

    #[test]
    fn parses_fixture_with_redirect_and_entities() {
        let hits = parse_html_results(FIXTURE, 10);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].url, "https://example.com/a");
        assert_eq!(hits[0].title, "Example A & more");
        assert_eq!(hits[0].snippet, "The snippet for A.");
        assert_eq!(hits[1].url, "https://direct.example.com/b");
    }

    #[test]
    fn respects_limit() {
        assert_eq!(parse_html_results(FIXTURE, 1).len(), 1);
    }

    #[test]
    fn lite_parses_plain_links() {
        let html = r#"<a href="https://x.dev/1" class="result-link">One</a>"#;
        let hits = parse_lite_results(html, 5);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].url, "https://x.dev/1");
        assert_eq!(hits[0].title, "One");
    }

    #[test]
    fn site_filter_appends_operator() {
        let q = build_query("rust cli", &Some("example.com".into()));
        assert_eq!(q, "rust cli site:example.com");
        assert_eq!(build_query("rust cli", &None), "rust cli");
    }

    #[test]
    fn wikipedia_results_parse_with_urls() {
        let body = r#"{"batchcomplete":"","query":{"searchinfo":{"totalhits":2},"search":[
            {"ns":0,"title":"Web scraping","pageid":1,"wordcount":10,
             "snippet":"collect <span class=\"searchmatch\">data</span> from sites"},
            {"ns":0,"title":"Headless browser","pageid":2,"wordcount":5,
             "snippet":"no GUI"}]}}"#;
        let hits = parse_wiki_results(body, 10);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].title, "Web scraping");
        assert_eq!(hits[0].url, "https://en.wikipedia.org/wiki/Web_scraping");
        assert!(hits[0].snippet.contains("data"));
        assert!(!hits[0].snippet.contains("span"));
    }
}
