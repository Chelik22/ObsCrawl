//! Shared helpers: URL slugs, markdown post-processing, link parsing.

use std::path::PathBuf;

use regex::Regex;

/// Filesystem slug for a page: host plus sanitized path segments.
pub fn slugify(url: &url::Url) -> String {
    let host = url.host_str().unwrap_or("site").replace('.', "_");
    let path = url.path().trim_matches('/');
    let mut slug = if path.is_empty() {
        "index".to_string()
    } else {
        path.split('/')
            .filter(|s| !s.is_empty())
            .map(sanitize_segment)
            .collect::<Vec<_>>()
            .join("_")
    };
    if slug.is_empty() {
        slug = "index".to_string();
    }
    let mut full = format!("{host}_{slug}");
    if full.chars().count() > 90 {
        full = full.chars().take(90).collect();
    }
    full
}

fn sanitize_segment(seg: &str) -> String {
    seg.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// First free path `dir/base.ext`, `dir/base-2.ext`, ...
pub fn unique_path(dir: &PathBuf, base: &str, ext: &str) -> PathBuf {
    let mut candidate = dir.join(format!("{base}.{ext}"));
    let mut n = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{base}-{n}.{ext}"));
        n += 1;
    }
    candidate
}

/// Post-process Obscura's Markdown dump:
/// 1. absolutize site-relative links `](/path)` against the page URL,
/// 2. trim trailing whitespace on lines,
/// 3. collapse runs of blank lines to a single blank line.
pub fn cleanup_markdown(md: &str, base: &url::Url) -> String {
    let relative = Regex::new(r"\]\((/[^)\s]*)([^)]*)\)").expect("static regex");
    let absolutized = relative.replace_all(md, |caps: &regex::Captures| {
        let rel = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let rest = caps.get(2).map(|m| m.as_str()).unwrap_or("");
        match base.join(rel) {
            Ok(u) => format!("]({u}{rest})"),
            Err(_) => format!("]({rel}{rest})"),
        }
    });

    let mut out = String::with_capacity(absolutized.len());
    let mut blanks = 0usize;
    for line in absolutized.lines() {
        let trimmed_end = line.trim_end();
        if trimmed_end.trim().is_empty() {
            blanks += 1;
            if blanks > 1 {
                continue;
            }
            out.push('\n');
        } else {
            blanks = 0;
            out.push_str(trimmed_end);
            out.push('\n');
        }
    }
    format!("{}\n", out.trim())
}

/// Extract http(s) links from a Markdown document's `](url)` targets.
/// Markdown images `![alt](url)` are skipped (not frontier URLs).
/// Used by the crawler to build the frontier from the same dump it already
/// fetched for content, instead of a second engine call.
pub fn parse_markdown_links(md: &str, base: &url::Url) -> Vec<String> {
    let re = Regex::new(r"(!?)\[[^\]]*\]\(([^)\s]+)[^)]*\)").expect("static regex");
    let mut out = Vec::new();
    for cap in re.captures_iter(md) {
        if cap.get(1).map(|m| m.as_str()) == Some("!") {
            continue; // image, not a link
        }
        let target = cap.get(2).map(|m| m.as_str()).unwrap_or("");
        if target.starts_with('#') {
            continue; // on-page anchor, not a frontier URL
        }
        let resolved = if target.starts_with("http://") || target.starts_with("https://") {
            Some(target.to_string())
        } else {
            base.join(target).ok().map(|u| u.to_string())
        };
        if let Some(u) = resolved {
            if u.starts_with("http://") || u.starts_with("https://") {
                out.push(u);
            }
        }
    }
    out
}

/// Parse `--dump links` output: lines of `URL<TAB>anchor text`.
#[allow(dead_code)] // tab-dump path kept for the engine's raw links dump consumers
pub fn parse_links(dump: &str, base: &url::Url) -> Vec<String> {
    let mut out = Vec::new();
    for line in dump.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let url_field = line.split('\t').next().unwrap_or("").trim();
        if url_field.is_empty() {
            continue;
        }
        let resolved = if url_field.starts_with("http://") || url_field.starts_with("https://") {
            Some(url_field.to_string())
        } else {
            base.join(url_field).ok().map(|u| u.to_string())
        };
        if let Some(u) = resolved {
            if u.starts_with("http://") || u.starts_with("https://") {
                out.push(u);
            }
        }
    }
    out
}

/// Extract `<loc>…</loc>` entries from a sitemap document.
pub fn parse_sitemap_locs(xml: &str) -> Vec<String> {
    let re = Regex::new(r"<loc>\s*([^<\s]+)\s*</loc>").expect("static regex");
    re.captures_iter(xml)
        .filter_map(|c| c.get(1).map(|m| m.as_str().trim().to_string()))
        .collect()
}

/// True when `candidate` stays in the crawl scope rooted at `start`.
/// Default scope is the start path (like firecrawl-local); `entire_domain`
/// widens it to the whole host.
pub fn in_scope(candidate: &url::Url, start: &url::Url, entire_domain: bool) -> bool {
    let same_host = match (candidate.host_str(), start.host_str()) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        _ => return false,
    };
    if !same_host {
        return false;
    }
    if candidate.scheme() != "http" && candidate.scheme() != "https" {
        return false;
    }
    if entire_domain {
        return true;
    }
    let start_path = start.path().trim_end_matches('/');
    let candidate_path = candidate.path();
    start_path.is_empty() || candidate_path.starts_with(start_path)
}

/// Strip the fragment and normalize a URL string for the visited-set.
pub fn normalize_for_visit(raw: &str) -> Option<String> {
    let mut parsed = url::Url::parse(raw).ok()?;
    parsed.set_fragment(None);
    Some(parsed.to_string())
}

/// Parse `--dump links` through scope/normalization for the crawler frontier.
#[allow(dead_code)] // superseded by parse_markdown_links for crawl; kept for tab-dump use
pub fn frontier_links(dump: &str, base: &url::Url, start: &url::Url, entire_domain: bool) -> Vec<String> {
    parse_links(dump, base)
        .into_iter()
        .filter_map(|raw| normalize_for_visit(&raw))
        .filter(|normalized| match url::Url::parse(normalized) {
            Ok(parsed) => in_scope(&parsed, start, entire_domain),
            Err(_) => false,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_is_stable_and_sanitized() {
        // url::Url percent-encodes the space, so "part 1" arrives as "part%201".
        let u = url::Url::parse("https://docs.example.com/guide/part 1/Setup?x=1").unwrap();
        assert_eq!(slugify(&u), "docs_example_com_guide_part_201_Setup");
        let root = url::Url::parse("https://example.com/").unwrap();
        assert_eq!(slugify(&root), "example_com_index");
    }

    #[test]
    fn markdown_cleanup_absolutizes_and_compacts() {
        let base = url::Url::parse("https://example.com/docs/").unwrap();
        let md = "# Title  \n\n\n\n   \n[rel](/login) and [abs](https://x.dev/a)\n\n\n";
        let cleaned = cleanup_markdown(md, &base);
        assert!(cleaned.contains("](https://example.com/login)"));
        assert!(cleaned.contains("](https://x.dev/a)"));
        assert_eq!(cleaned.matches("\n\n").count(), 1, "blank runs collapse");
        assert!(!cleaned.contains("  \n"), "trailing spaces trimmed");
    }

    #[test]
    fn links_parse_tabs_and_resolve_relative() {
        let base = url::Url::parse("https://example.com/a/").unwrap();
        let dump = "https://x.dev/one\tOne\n/rel/two\tTwo\nmailto:a@b.c\tMail\n\n\t\n";
        let links = parse_links(dump, &base);
        assert_eq!(links, vec!["https://x.dev/one", "https://example.com/rel/two"]);
    }

    #[test]
    fn scope_follows_firecrawl_defaults() {
        let start = url::Url::parse("https://site.dev/docs/intro").unwrap();
        let same_branch = url::Url::parse("https://site.dev/docs/intro/quick-start").unwrap();
        let outside_branch = url::Url::parse("https://site.dev/blog/post").unwrap();
        let other_host = url::Url::parse("https://other.dev/docs/x").unwrap();
        let ftp = url::Url::parse("ftp://site.dev/file").unwrap();
        assert!(in_scope(&same_branch, &start, false));
        assert!(!in_scope(&outside_branch, &start, false));
        assert!(in_scope(&outside_branch, &start, true));
        assert!(!in_scope(&other_host, &start, true));
        assert!(!in_scope(&ftp, &start, true));
    }

    #[test]
    fn sitemap_locs_extracts_and_trims() {
        let xml = "<urlset><url><loc> https://a.dev/ </loc></url><url><loc>https://b.dev/</loc></url></urlset>";
        assert_eq!(parse_sitemap_locs(xml), vec!["https://a.dev/", "https://b.dev/"]);
    }

    #[test]
    fn markdown_links_extract_and_resolve() {
        let base = url::Url::parse("https://example.com/docs/").unwrap();
        let md = "# T\n[rel](/login) ![img](/x.png) [abs](https://x.dev/a) [ref](#foot)\n";
        let links = parse_markdown_links(md, &base);
        assert_eq!(links, vec!["https://example.com/login", "https://x.dev/a"]);
    }
}
