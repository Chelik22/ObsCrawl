# Changelog

All notable changes to ObsCrawl are documented here.
Format follows Keep a Changelog; versions follow SemVer.

## [Unreleased]

### Added

- **Feature audit against Firecrawl Local.** `FEATURES.md` compares
  ObsCrawl 0.1.0 with Firecrawl Local 0.1.1 (read from the installed
  binary's `--help`), self-hosted Firecrawl, and Firecrawl Cloud. Outcome:
  parity on the core scrape/crawl/map surface; five gaps worth taking
  (main-content extraction, Firecrawl-shaped JSON, serve/batch, MCP
  passthrough, `--user-agent`), and search/LLM-extract deliberately not
  planned — Firecrawl Local itself has no offline search and skips LLM
  formats, and the calling agent is the LLM.

## 0.1.0 — 2026-12-07

First public skeleton. Design note: all network traffic goes through the
Obscura engine binary (`fetch`/`scrape`/`serve`) — ObsCrawl itself performs no
direct HTTP, so stealth/transport behaviour is the engine's, and the CLI
carries no network stack of its own.

### Added

- `fetch` — one URL through Obscura with `markdown|html|text|links|assets|original`
  dumps; Markdown output is post-processed (relative links absolutized,
  whitespace noise collapsed) unless `--raw`.
- `scrape` — parallel multi-URL passthrough to `obscura scrape` with
  concurrency control.
- `crawl` — BFS site traversal: per-page Markdown files + `index.json`,
  depth/limit filters, include/exclude path regexes, same-host scope with
  `--entire-domain` widening, robots.txt compliance via `texting_robots`,
  per-host politeness delay.
- `map` — URL discovery from sitemap.xml (including sitemap index files) plus
  homepage links, with `--search` filtering.
- `screenshot` — full-page PNG via Obscura's native capture.
- `doctor` — engine discovery and version report.
- Global `--engine` flag and `OBSCURA_BIN` env override for the engine path.
- README with command table, crawling-behaviour notes, engine discovery
  order, credits, and roadmap (docs; no behaviour change).
- GitHub Actions CI (build + test on ubuntu-latest and windows-latest).
- `contrib/firecrawl-local-shim` — a stand-in "Chrome" executable so
  firecrawl-local renders through the Obscura engine instead of Chrome.

### Decisions

- The crawler fetches each page twice (Markdown, then links) instead of
  parsing HTML itself: this keeps Obscura's own converter as the single
  source of Markdown truth and keeps ObsCrawl's dependency tree free of any
  HTML-parsing stack. Revisit if two-pass crawling shows up in profiling.
- robots.txt and sitemaps are fetched through the engine like any other page.
