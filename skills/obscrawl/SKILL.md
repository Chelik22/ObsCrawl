---
name: obscrawl
description: Fetch, scrape, crawl, map, screenshot and act on websites through the obscrawl CLI (Obscura engine, no Chrome). Use whenever the user asks to fetch or extract a page, turn a URL or a whole site into Markdown, list a site's URLs, capture screenshots, run in-page actions (click/scroll), or get Firecrawl-shaped JSON. Prefer obscrawl over manual HTTP for anything JavaScript-rendered or multi-page.
---

# ObsCrawl

ObsCrawl turns websites into Markdown through the Obscura headless browser
(Rust + V8). All network traffic goes through the `obscura` engine binary;
there is no HTTP stack in ObsCrawl itself.

## Before first use

1. Check the tool: `obscrawl --version` and `obscrawl doctor`.
   `doctor` reports the engine path/version. If either binary is missing,
   see "Setup" at the bottom before telling the user it is broken.
2. Only `http(s)` URLs are accepted. `file://` and other schemes are
   intentionally refused (local-file read protection). Do not work around
   this.

## Command cookbook

```bash
# One page -> Markdown (default; fast-first, safe re-request for JS pages)
obscrawl fetch https://example.com/page

# Firecrawl-v1-shaped JSON envelope (success / data.markdown / data.metadata)
obscrawl fetch https://example.com/page --format firecrawl-json

# Narrow to the article (engine-side CSS selector)
obscrawl fetch https://example.com/post --selector article

# Detect the main content container automatically (probe eval, dumps only it)
obscrawl fetch https://example.com/post --main-content

# Raw page HTML / plain text / link list / raw body
obscrawl fetch <url> --format html|text|links|assets|original

# Many pages, Firecrawl-shaped JSON array
obscrawl scrape <url1> <url2> --format firecrawl-json

# Whole site (or a section): .md per page + index.json
obscrawl crawl https://example.com/docs --limit 50 --out ./docs-out
#   scope: same host, under the start path; widen with --entire-domain
#   filters: --include <regex> --exclude <regex>   robots.txt respected by default

# URL inventory: sitemap.xml (incl. sitemap-index) + homepage links
obscrawl map https://example.com --search docs

# Full-page screenshot
obscrawl screenshot <url> -o page.png

# In-page actions, then screenshot of the result
obscrawl act <url> --action "click:#cookie-accept" --action "wait:500" \
  --action "scroll:bottom" --screenshot after.png

# Session identity: proxy + timezone per call (Linux hosts honor timezone)
obscrawl fetch <url> --proxy socks5://127.0.0.1:1080 --timezone "America/New_York"
```

Every command also accepts `--stealth`, `--user-agent <ua>`, `--timeout <s>`
and the global `--engine <path>` override.

## Behavior you must know (do not fight it)

- **Crawl scope** is same host under the start path by default. Use
  `--entire-domain` for the whole host. Crawl frontier comes from page
  Markdown, so JS-only navigation links are invisible there; run
  `obscrawl map` first when completeness matters more than speed.
- **`--limit` is exact**: output files and `index.json` never exceed it.
- **`act` runs your JS in the page** after its load event; the engine does
  not await promises, so read post-action state via `--screenshot`, not
  from stdout text.
- **`--delay` is real per-host pacing** (default 250 ms between requests
  to the same host). Do not raise concurrency without a reason; robots.txt
  is honored unless `--ignore-robots` is passed (then it is on the user).
- **Politeness**: keep `--limit` modest on sites you do not own; failed
  pages are skipped with `[skip]` lines on stderr.

## Setup

- ObsCrawl needs the Obscura engine (v0.2.8+) reachable via `--engine`,
  `OBSCURA_BIN`, well-known paths, or `PATH`; `obscrawl doctor` explains
  what it found.
- Build/install from the repo: `cargo install --path .` (Rust 1.80+).
- MCP alternative: `obscrawl mcp` exposes the same commands as MCP tools
  over stdio for agents that prefer MCP; the CLI above is faster to start
  and gives the same results.
