# Changelog

*Читать по-русски: [CHANGELOG.ru.md](CHANGELOG.ru.md)* (translation may lag
behind this file)

All notable changes to ObsCrawl are documented here.
Format follows Keep a Changelog; versions follow SemVer.

## 0.2.0 — 2026-12-07

The agent-facing release: ObsCrawl becomes drivable by AI tools, not just
by humans at a shell.

### Added

- **Feature audit against Firecrawl Local.** `FEATURES.md` compares
  ObsCrawl 0.1.0 with Firecrawl Local 0.1.1 (read from the installed
  binary's `--help`), self-hosted Firecrawl, and Firecrawl Cloud. Outcome:
  parity on the core scrape/crawl/map surface; the gaps and their verdicts
  are tracked there and drove this release's scope.
- `mcp` — MCP server over stdio (newline-delimited JSON-RPC 2.0) exposing
  `fetch` / `scrape` / `crawl` / `map` / `screenshot` / `act` as tools for
  AI agents. Tool errors come back as `isError` results, not protocol
  failures; dumps never touch the protocol stream.
- `act` — ordered in-page actions (`click:<css>`, `scroll:<px|bottom>`,
  `wait:<ms>`, `eval:<js>`) composed into a single engine eval, with an
  optional `--screenshot` capturing the post-action page state in the same
  page session.
- `--user-agent` on fetch, scrape, crawl, screenshot, act (engine flag
  passthrough).
- `--selector` on fetch — CSS-scoped dumps (`fetch <url> --selector
  article --format text`), the engine narrows before converting.

### Changed

- `screenshot` now prints the engine's capture envelope (scroll state,
  viewport) to stdout and verifies the PNG exists, instead of being silent.

### Decisions

- Actions v1 run inside one eval because `obscura fetch --eval` does not
  await promises: async side effects happen but only synchronous returns
  come back as text, so the visible outcome is the same-invocation
  screenshot. Multi-step textual round-trips need a persistent session —
  `obscura serve` + CDP is the roadmap for 0.3, not a hand-rolled network
  stack.
- The MCP layer calls the same library functions as the CLI (no subprocess
  per tool), so protocol stdout stays clean while crawl progress keeps
  flowing to stderr.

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
