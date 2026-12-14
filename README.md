# ObsCrawl

[![crates.io](https://img.shields.io/crates/v/obscrawl.svg)](https://crates.io/crates/obscrawl)
[![CI](https://github.com/Chelik22/ObsCrawl/actions/workflows/ci.yml/badge.svg)](https://github.com/Chelik22/ObsCrawl/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Turn websites into clean Markdown for LLMs, locally, without Chromium.**

<p align="center">🇬🇧 <a href="README.md">English</a> · 🇷🇺 <a href="README.ru.md">Русский</a> · 🇰🇿 <a href="README.kk.md">Қазақша</a></p>

<p align="center"><img src="docs/demo.gif" alt="obscrawl crawl: a site becomes a folder of Markdown files" width="760"></p>

ObsCrawl is a crawling CLI and MCP server built on
[Obscura](https://github.com/h4ckf0r0day/obscura), a headless browser
written in Rust with an embedded V8. Obscura renders the JavaScript;
ObsCrawl adds everything around it that you need to actually collect a
site: crawl queue, `robots.txt`, sitemaps, Markdown output, change
tracking, anti-bot retries, PDF export, and tools AI agents can call.

```bash
obscrawl crawl https://docs.example.com --limit 200 --out docs-md
# -> docs-md/*.md (one file per page) + index.json
```

- **Light.** 43 MB of RAM for a JS-rendered page where Chrome-based tools
  use 550+ MB. Run 10–20 workers on a small VPS.
- **Local.** No account, no API key, no cloud. MIT license.
- **Agent-ready.** `obscrawl mcp` plugs into Claude Code, Cursor and any
  MCP client; `obscrawl serve` gives the same tools over its own HTTP API.
- **Firecrawl-compatible output.** `--format firecrawl-json` returns the
  Firecrawl v1 response shape (`success`, `data.markdown`,
  `data.metadata`), so code that already parses Firecrawl results can read
  ObsCrawl output unchanged. Plain Markdown is the default.

## Install

**Easiest: one archive, ready to run.** Each holds `obscrawl` (~3 MB) and
the Obscura engine (~80 MB). Download the one for your system, unpack,
run `obscrawl doctor`.

| System | Download |
|---|---|
| Windows | [obscrawl-windows-x64.zip](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-windows-x64.zip) |
| macOS, Apple chip (M1–M4) | [obscrawl-macos-apple-silicon.tar.gz](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-macos-apple-silicon.tar.gz) |
| macOS, Intel | [obscrawl-macos-intel.tar.gz](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-macos-intel.tar.gz) |
| Linux | [obscrawl-linux-x64.tar.gz](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-linux-x64.tar.gz) |
| Linux on ARM (Raspberry Pi, ARM servers) | [obscrawl-linux-arm64.tar.gz](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-linux-arm64.tar.gz) |

**Or build it yourself:**

1. `cargo install obscrawl` (Rust 1.80+), or clone this repo and run
   `cargo install --path .`
2. Download the Obscura engine: the `-stealth` archive for your OS from
   [Obscura releases](https://github.com/h4ckf0r0day/obscura/releases)
   (v0.2.8+). One archive covers both normal and stealth mode.
3. Put `obscura` next to `obscrawl`, or on your `PATH`, or set
   `OBSCURA_BIN=/path/to/obscura`. Then check:

```bash
obscrawl doctor
```

## Quick start

```bash
# One page -> Markdown (JavaScript rendered)
obscrawl fetch https://quotes.toscrape.com/js/

# Only the article body, as Firecrawl-v1-shaped JSON
obscrawl fetch https://example.com/post --main-content --format firecrawl-json

# Whole section of a site -> folder of .md files + index.json
obscrawl crawl https://quotes.toscrape.com --limit 50 --out my-out

# Zip that folder for a RAG pipeline
obscrawl pack my-out --out my-site.zip

# All URLs of a site (sitemap.xml + homepage links)
obscrawl map https://quotes.toscrape.com

# Screenshot, PDF, llms.txt
obscrawl screenshot https://example.com -o page.png
obscrawl pdf https://example.com -o page.pdf
obscrawl llms https://example.com --output llms.txt

# Click the cookie banner, scroll, then screenshot
obscrawl act https://example.com \
  --action "click:#cookie-accept" --action "wait:500" \
  --action "scroll:bottom" --screenshot after.png
```

## Use it from an AI agent (MCP)

```json
{
  "mcpServers": {
    "obscrawl": { "command": "obscrawl", "args": ["mcp"] }
  }
}
```

Tools: `fetch`, `scrape`, `crawl`, `map`, `screenshot`, `act`. There is
also an [Agent Skill](skills/obscrawl/SKILL.md)
(`npx skills add Chelik22/ObsCrawl --skill obscrawl -a <your-agent>`) and
a hand-off doc for agents that install tools themselves:
[INSTALL-FOR-AI-AGENTS.md](INSTALL-FOR-AI-AGENTS.md).

## Benchmarks

Windows 11, live sites, 2026-12-07. `obscrawl` (Obscura 0.2.8) vs
`firecrawl-local` 0.1.1 driving Chrome. Peak RAM of the whole process tree.

![Peak RAM and wall time: ObsCrawl vs firecrawl-local + Chrome](docs/benchmarks.png)

| Task | ObsCrawl | firecrawl-local + Chrome |
|---|---|---|
| Hacker News front page | 2.1 s, 43 MB | 3.0 s, 552 MB |
| Wikipedia article | 2.7 s, 115 MB | 3.1 s, 613 MB |
| GitHub Trending | 4.0 s, 129 MB | **3.5 s**, 663 MB |
| Habr feed (heavy JS) | 10.4 s, 250 MB | timed out twice (1.1 GB peak) |
| Crawl, 20 pages, 10 workers | 9.5 s, 384 MB | 12.4 s, 871 MB |

Not a lab benchmark: one machine, live sites. Chrome wins GitHub on
navigation time, and a plain HTTP fetch (no browser at all) beats both on
server-rendered pages. Method, raw CSVs and the losing cases:
[BENCHMARKS.md](BENCHMARKS.md).

## How it compares

| | ObsCrawl | crawl4ai | Firecrawl (self-hosted) | Jina Reader API | Obscura alone |
|---|---|---|---|---|---|
| Install | 2 binaries | Python + Playwright + Chromium | Docker stack (API, workers, Redis, Playwright) | none (hosted) | 1 binary |
| Browser | Obscura (Rust + V8) | Chromium | Chromium | Chromium (their servers) | Obscura |
| RAM per rendered page | tens of MB | hundreds of MB | hundreds of MB | n/a | tens of MB |
| Site crawl, robots, sitemaps | yes | yes | yes | single pages | no |
| MCP server | yes | yes (Docker server) | yes (separate package) | yes | yes (page-level) |
| LLM-based extraction | no | yes | yes | no | no |
| Data leaves your machine | no | no | no | yes | no |
| License | MIT | Apache-2.0-based | AGPL-3.0 | hosted service | Apache-2.0 |

Pick **crawl4ai** or **Firecrawl** if you want LLM extraction built in and
don't mind running Chromium. Pick **ObsCrawl** if you want a small,
scriptable, fully local tool that gets Markdown out of JS-heavy sites on
modest hardware.

## Commands

Global flag: `--engine <path>` (`-e`). Run `obscrawl <command> --help` for
everything.

| Command | What it does | Main flags |
|---|---|---|
| `fetch <url>` | One page to Markdown / HTML / text / links / JSON | `--format markdown\|html\|text\|links\|assets\|original\|firecrawl-json`, `--main-content`, `--selector <css>`, `--eval <js>`, `--extract contacts`, `--wait <s>`, `--output <file>` |
| `scrape <url>...` | Many URLs in parallel | `--concurrency 10`, `--format` |
| `crawl <url>` | Breadth-first site crawl to `.md` files + `index.json` | `--limit 100`, `--max-depth 3`, `--concurrency 6`, `--delay 250`, `--include/--exclude <regex>`, `--entire-domain`, `--follow <css>`, `--sessions <file>`, `--no-track-changes`, `--ignore-robots` |
| `map <url>` | List URLs from sitemaps and homepage links | `--limit 500`, `--search <text>` |
| `screenshot <url>` | Full-page PNG | `-o screenshot.png` |
| `pdf <url>` | Browser-rendered PDF | `-o page.pdf` |
| `act <url>` | Click / scroll / wait / eval in one page session | `--action ...` (repeatable), `--screenshot <png>` |
| `llms <url>` | Generate `llms.txt` for a site | `--limit 20`, `--output llms.txt` |
| `pack <dir>` | Zip a crawl output for RAG ingestion | `--out obscrawl-pack.zip` |
| `mcp` | MCP server over stdio | — |
| `serve` | Local HTTP API with the same tools | `--port 8090`, `--allow-remote` |
| `doctor` | Show which engine is used and its version | — |

Network flags on fetch, scrape, crawl, screenshot, pdf, act:
`--stealth`, `--proxy <url>`, `--user-agent <ua>`, `--timezone <tz>`
(Linux only), `--timeout <s>`. `fetch` and `crawl` also retry blocked or
empty pages automatically: plain, then stealth, then stealth with a longer
settle.

## Limits, honestly

- Links that exist only inside JavaScript menus are not followed by
  `crawl`; use `map` when completeness matters.
- No captcha solving and no built-in proxy pool. Hard bot walls need your
  own proxy (`--proxy` or a [session pool](docs/GUIDE.md#session-pools)).
- No keyless web search (public backends throttle it); a self-hosted
  SearXNG backend is planned.
- `firecrawl-json` has `statusCode: null` and no page title (the engine
  does not expose them).

More: [docs/GUIDE.md](docs/GUIDE.md) covers crawl scope rules, the anti-bot
ladder, session pools, the HTTP API, Playwright over the same engine, and
the security model.

## Contributing

Issues and pull requests are welcome. Before a PR: `cargo test` must pass,
new code should not add `cargo clippy` warnings, and notable changes get a line in
[CHANGELOG.md](CHANGELOG.md). ObsCrawl never opens its own network
connections for scraping: all traffic goes through the Obscura engine.
Please keep it that way.

## Credits and license

- [Obscura](https://github.com/h4ckf0r0day/obscura) (Apache-2.0) does all
  fetching and rendering. ObsCrawl calls its binary; it does not modify
  or embed it.
- Inspired by [Firecrawl](https://github.com/firecrawl/firecrawl)'s
  command set and JSON shape. No Firecrawl code is used, and ObsCrawl is
  not affiliated with Firecrawl ("Firecrawl" is a trademark of its owner).
- MIT. See [LICENSE](LICENSE).
