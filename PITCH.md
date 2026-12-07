# ObsCrawl pitch

*Read this in Russian: [PITCH.ru.md](PITCH.ru.md)*

## One-liner

ObsCrawl combines the fast, low-RAM Rust browser Obscura (embedded V8, JavaScript rendering) with the feature set of Firecrawl (`fetch`, `scrape`, `crawl`, `map`, screenshots, actions, MCP, HTTP API).

## 30-second story

ObsCrawl puts Firecrawl-style site crawling and agent tooling on top of the Obscura browser engine. Instead of spawning Chromium for every rendered job (550 MB to 1.1 GB of RAM per task), ObsCrawl runs JavaScript rendering in Obscura's embedded V8 engine while giving you the full workflow layer: breadth-first `crawl` with `robots.txt` and per-host `--delay`, `map` from sitemaps, Markdown cleanup, `--format firecrawl-json`, `screenshot`, scripted `act` steps, an `mcp` stdio server, and an HTTP control API (`serve`).

One Rust binary. MIT license. Fully local, nothing leaves your machine.

## Proof by numbers

Measured on Windows 11 (2026-12-07) comparing `obscrawl` (release build, Obscura 0.2.8) against `firecrawl-local` 0.1.1 running Chrome (`--browser always`). Full method and raw CSVs live in [BENCHMARKS.md](BENCHMARKS.md), [bench/results.csv](bench/results.csv), and [bench/results-scale.csv](bench/results-scale.csv).

| Task | ObsCrawl | firecrawl-local + Chrome |
|---|---|---|
| Hacker News, front page | 2.1 s, 43 MB | 3.0 s, 552 MB (rate-limit stub on 2 of 4 runs) |
| Wikipedia ("Web scraping") | 2.7 s, 115 MB | 3.1 s, 613 MB |
| Habr feed | 10.4 s, 250 MB | failed twice (30 s timeout, 1.1 GB peak) |
| GitHub Trending | 4.0 s, 129 MB | 3.5 s, 663 MB |
| `quotes.toscrape.com/js/` | 2.4 s, 43 MB | 3.9 s, 584 MB |
| Crawl, 5 pages | 5.3 s, 231 MB | 6.7 s, 744 MB |
| Crawl, 20 pages (`-c 10`) | 9.5 s, 384 MB | 12.4 s, 871 MB |
| Crawl, 20 pages (`-c 20`) | 7.8 s, 758 MB | not tested |

Peak RAM is 2.3x to 13x lower on every tested task. On a 20-page crawl at concurrency 20, ObsCrawl finishes in 7.8 s at 758 MB: still faster and lighter than `firecrawl-local` + Chrome at concurrency 10 (12.4 s, 871 MB).

Honest caveats:

- **Static HTTP wins on plain server-rendered HTML.** `firecrawl-local --browser never` fetched Habr in 1.29 s at 22 MB. Browser rendering applies when pages depend on JavaScript.
- **Navigation gap on GitHub.** Chrome finished GitHub Trending 0.5 s sooner because of navigation time inside Obscura.
- **Bot detection still exists.** `old.reddit.com` blocked both tools in Run 1. DuckDuckGo throttles engine fingerprints even in `--stealth` mode, which is why `search` was removed in 0.4.0 until a self-hosted SearXNG backend lands.

## Three questions you will get

**Why this when there is already Firecrawl?**
Firecrawl is AGPL-3.0, and its rendered mode relies on Chromium (550 MB to 1.1 GB peak RAM in our runs). ObsCrawl is MIT, runs completely offline with zero cloud fallbacks, and cuts RAM by 2.3x to 13x on Obscura. Use Firecrawl if you want its cloud ecosystem. Use ObsCrawl when you want local JavaScript rendering and crawling without Chromium's memory bill.

**Why not curl or requests?**
`curl` does not run JavaScript and dumps raw HTML. ObsCrawl executes page scripts in V8, returns cleaned Markdown or `firecrawl-json`, parses `robots.txt`, reads `sitemap.xml`, enforces `--delay` per host, and runs breadth-first crawls in one command.

**Why not Obscura alone?**
Obscura alone stops at four low-level commands (`fetch`, `scrape`, `serve`, `mcp`). It has no crawl frontier, no `robots.txt` cache, no `sitemap.xml` discovery, no Markdown link absolutization, no `index.json`, no `--limit` budget, no `act` action composer, and no HTTP wrapper matching the MCP schema. ObsCrawl is that missing workflow layer.

## One screen of commands

```bash
obscrawl fetch https://quotes.toscrape.com/js/
obscrawl crawl https://quotes.toscrape.com --limit 50 --out ./out
obscrawl act https://example.com --action "click:#consent" --action "wait:500" --screenshot after.png
obscrawl mcp
obscrawl serve --port 8090
```

Built with Rust 1.80+, verified with `cargo test` and CI on Linux and Windows. License: MIT. Engine: Obscura (Apache-2.0), called as an external binary.
