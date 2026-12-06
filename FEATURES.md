# ObsCrawl vs Firecrawl — feature audit

*Читать по-русски: [FEATURES.ru.md](FEATURES.ru.md)*

An honest inventory: what the Firecrawl family actually has, what ObsCrawl
has today, and what we plan to take. Compared against **Firecrawl Local
0.1.1** (installed on this machine, `--help` read on 2026-12-07),
**self-hosted Firecrawl** (the Docker stack), and **Firecrawl Cloud**
(feature tables from the official docs and the Local README).

Short version: ObsCrawl is at parity with Firecrawl Local on the core
`scrape` / `crawl` / `map` surface, ahead of it in a few places (politeness
delay, `index.json`, no Chrome, MIT), and behind it in five concrete
features, all listed at the bottom with a verdict each.

## Status legend

- ✅ have it
- ⚠️ partial (different shape or scope)
- ❌ don't have it
- ☁️ only via Firecrawl Cloud (even in firecrawl-local, the work leaves your
  machine)

## Scrape

| Feature | Firecrawl Local 0.1.1 | ObsCrawl 0.1.0 | Verdict |
|---|---|---|---|
| One URL → Markdown | ✅ `scrape` | ✅ `fetch` | parity |
| Output formats | markdown, html, rawHtml, links | markdown, html, text, links, assets, original + `--eval <js>` | parity+ |
| Main-content extraction (drop nav/footers) | ✅ default on, `--full-page` to disable | ⚠️ `fetch --selector <css>` since 0.2.0 (engine-side CSS narrowing; no automatic article detection) | **Gap 1 — partially closed; automatic detection still open** |
| Many URLs in parallel | ✅ `-c 16` | ✅ `scrape --concurrency` | parity |
| Firecrawl-shaped JSON envelope | ✅ | ⚠️ own JSON shape | **Gap 2 — optional** |
| User-Agent override | ✅ `--user-agent` | ✅ since 0.2.0 (fetch/scrape/crawl/screenshot/act) | closed |
| LLM formats (`json`, `summary`) | ❌ skipped with a warning | ❌ | skip: the calling agent *is* the LLM |
| `extract` (LLM structured data) | ❌ local (self-host: bring your own provider) | ❌ | skip: same reason |

## Crawl

| Feature | Firecrawl Local 0.1.1 | ObsCrawl 0.1.0 | Verdict |
|---|---|---|---|
| BFS crawl with limit/depth | ✅ `--limit --max-depth` | ✅ `--limit --max-depth` | parity |
| Scope control | `--entire-domain`, `--include/--exclude` regex (URL path) | same flags (regex on full URL) | parity |
| robots.txt respected | ✅ (default; `--ignore-robots`) | ✅ (default; per-host cache; `--ignore-robots`) | parity |
| Politeness delay between same-host fetches | ❌ no flag | ✅ `--delay` (default 250 ms) | ours+ |
| Per-page Markdown files into `--out` | ✅ | ✅ | parity |
| Crawl index (`index.json`: url/file/depth) | ❌ | ✅ | ours+ |
| Batch-scrape API / async jobs | ✅ via `serve` (in-memory, expires after 1 h) | ❌ | **Gap 3 — via `serve`, roadmap** |
| Webhooks, persistent jobs | ❌ (Local) | ❌ | skip: CLI doesn't need a queue |
| In-page actions (click/scroll/wait) | ❌ ignored locally | ✅ `act` since 0.2.0 (single-session eval + screenshot; awaited text results need the CDP `serve` roadmap) | ours now (Firecrawl Local ignores actions entirely) |

## Map

| Feature | Firecrawl Local 0.1.1 | ObsCrawl 0.1.0 | Verdict |
|---|---|---|---|
| URLs from sitemap + start page | ✅ (default limit 5000) | ✅ (default limit 500, reads sitemap-index children too) | parity |
| `--search` filter | ✅ | ✅ | parity |

## Browser / engine

| Feature | Firecrawl Local 0.1.1 | ObsCrawl 0.1.0 | Verdict |
|---|---|---|---|
| JavaScript rendering | local Chrome (or a CDP shim) | Obscura (Rust + V8) native — no Chrome at all | ours: ~20–33 MB engine vs hundreds for Chrome |
| Screenshots | ✅ if Chrome installed | ✅ via the engine | parity |
| Actions (click, scroll, wait) | ❌ ignored locally | ✅ `act` since 0.2.0 (one-session eval; screenshot captures post-action state) | ours |
| Stealth / anti-bot | Chrome's own fingerprint | engine `--stealth` (fingerprint; TLS impersonation in the stealth build) | ours |
| SSRF guard | ✅ `--public-only`, private ranges blocked | ✅ engine blocks private ranges by default | parity (engine's) |

## Platform

| Feature | Firecrawl Local 0.1.1 | ObsCrawl 0.1.0 | Verdict |
|---|---|---|---|
| HTTP API (`/v2` on one port) | ✅ `serve` (scrape, map, crawl, batch, health) | ❌ | **Gap 3 — roadmap** |
| MCP server for AI agents | ✅ `mcp` | ✅ `obscrawl mcp` since 0.2.0 (fetch/scrape/crawl/map/screenshot/act) | closed |
| Web search | ☁️ forwarded to Firecrawl Cloud (rate-limited keyless; dies with `FIRECRAWL_CLOUD=off`) | ❌ | skip: Local has no offline search either; pairing ObsCrawl with a search API (e.g. Tavily) is the equivalent |
| Cloud accounts / login / Alexandria / `init` | ☁️ yes | ❌ | ours: nothing ever leaves the machine |
| License | AGPL-3.0 | MIT | ours: embeddable anywhere |
| llms.txt generation | ☁️ cloud | ❌ | maybe later, low priority |

## Remaining gaps after 0.2.0

1. **Main-content extraction** — `fetch --selector <css>` (0.2.0) narrows
   dumps via the engine, but automatic "give me the article, not the
   nav/footers" detection still needs a real HTML-parsing decision (see the
   CHANGELOG note on keeping ObsCrawl HTML-parser-free).
2. **Firecrawl-shaped JSON envelope** — drop-in compatibility for tooling
   that already speaks Firecrawl. Cheap to add as `scrape --format
   firecrawl-json`.
3. **`serve` (HTTP API) + batch scrape** — long-running engine session with
   a `/v2`-style API. Also unlocks multi-step `act` text round-trips via
   CDP (awaited results).

Deliberately not planned: web search (Firecrawl Local has no offline search
either — its search is a cloud call), LLM extract/`json`/`summary` (the
agent driving ObsCrawl is the LLM), webhooks/persistent job queues (CLI
scope).

Closed by 0.2.0: MCP server for agents, `--user-agent`, in-page `act`
actions (Firecrawl Local ignores actions; cloud-only there).

## Why ObsCrawl exists at all (vs raw Obscura, vs firecrawl-local)

**vs raw Obscura:** the engine ships `fetch` / `scrape` / `serve` / `mcp`
only. There is no crawl frontier, no depth/limit/filters, no robots.txt
logic per host, no sitemap reading, no Markdown cleanup, no per-page files
with an index, no politeness pacing. That orchestration layer is exactly
what ObsCrawl adds — the "autopilot" over the engine's "motor".

**vs firecrawl-local:** it is a great AGPL tool and is already in use on
this machine (it backs the harness's scrape plugin, rendered through
Obscura via the shim in `contrib/`). ObsCrawl does not replace it locally.
ObsCrawl's distinct niche: original **MIT** code (AGPL cannot be reused
here), **Obscura-native** (no Chrome process, ever), **zero cloud** (no
accounts, no keyless cloud fallbacks, nothing leaves the machine), and a
~2 MB single binary.
