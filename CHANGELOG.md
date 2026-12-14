# Changelog

*Читать по-русски: [CHANGELOG.ru.md](CHANGELOG.ru.md)* (translation may lag
behind this file)

All notable changes to ObsCrawl are documented here.
Format follows Keep a Changelog; versions follow SemVer.

## 0.9.2 — 2026-12-14

Simpler downloads (one archive per platform, Linux ARM added), a re-crawl
index fix, and MCP pdf/llms/pack.

### Added

- Kazakh README (`README.kk.md`) and a flag language bar (English,
  Russian, Kazakh) above the demo GIF in every README.
- Linux on ARM (`aarch64-unknown-linux-gnu`) release archive, built on a
  native ARM runner with the matching Obscura engine.
- MCP tools `pdf`, `llms` and `pack` (the CLI already had them).

### Changed

- Release assets simplified: one ready-to-run archive per platform with a
  plain name and no version (`obscrawl-windows-x64.zip`,
  `obscrawl-linux-x64.tar.gz`, `obscrawl-linux-arm64.tar.gz`,
  `obscrawl-macos-apple-silicon.tar.gz`, `obscrawl-macos-intel.tar.gz`),
  so `releases/latest/download/<name>` is a stable link. CLI-only archives
  are gone (use `cargo install obscrawl`), and the per-file `.sha256`
  files are replaced by one `SHA256SUMS`. READMEs link each archive
  directly. The packaging step now fails the release when `obscrawl
  doctor` cannot find the bundled engine.
- Escalation ladder: a short page with no wall markers gets one retry with
  the adaptive settle and is then returned as is; stealth runs only when a
  block page is actually seen.

### Fixed

- Re-crawl into the same folder: a changed page was written to a new
  `page-2.md` while `index.json` still named the stale `page.md`, and a
  name collision inside one crawl made the index point at the wrong file.
  `index.json` now records the file each page is really in, and a changed
  page is rewritten in place.
- Windows release `.sha256` files had CRLF line endings, so `sha256sum -c`
  on Linux/macOS could not read them. They are now written with LF.

## 0.9.1 — 2026-12-14

Launch-readiness release: fixes, prebuilt binaries, rewritten docs.

### Fixed

- `pdf` silently ignored `--user-agent`, `--proxy` and `--timezone`; they
  now reach the engine's CDP server.
- `crawl --track-changes` could not be turned off (a flag that defaulted
  to true). Replaced by `--no-track-changes`; tracking stays on by default.
- Removed an unreachable duplicate `pdf` match arm and dead CDP helpers;
  the build is warning-free again.

### Changed

- Engine discovery no longer probes a hard-coded `D:\bin\obscura` path.
  New well-known spot: next to the `obscrawl` executable (or an `obscura/`
  subfolder there), so a release archive with both binaries just works.
  Order is now `--engine`, `OBSCURA_BIN`, next to obscrawl,
  `/usr/local/bin` and `/usr/bin` (Unix), then `PATH`.
- README rewritten: shorter, honest comparison table (crawl4ai, Firecrawl
  self-hosted, Jina Reader, raw Obscura), complete command table. Details
  moved to `docs/GUIDE.md`, which also fixes stale statements (Crawl-delay
  is honored, session pools are shipped, `/health` reports the crate
  version).

### Added

- `release.yml`: pushing a `v*` tag builds obscrawl for Windows x64, Linux
  x64 and macOS (arm64 + x64) and attaches archives with SHA-256 sums to a
  GitHub Release. Each platform gets a CLI-only archive and a ready-to-run
  `-with-engine` bundle (obscrawl + unmodified Obscura engine v0.2.9 +
  its Apache-2.0 license + QUICKSTART.txt).
- README: demo GIF (`docs/demo.gif`, rendered from a real captured crawl
  run) and a benchmark chart (`docs/benchmarks.png`).
- `INSTALL-FOR-AI-AGENTS.md`: three install paths (bundle, CLI only,
  build from source).

## 0.9.0 — 2026-12-07

`obscrawl pdf`: browser-grade page-to-PDF export through a minimal CDP
client. This also lays the foundation for long-lived engine sessions
(awaited text results, multi-step act) in future releases.

### Added

- **`obscrawl pdf <url>`** — renders the page in a fresh engine session
  and writes a browser-grade PDF (print-background on). Flow: spawn
  `obscura serve` on a scanned free port (ready-file handshake, up to 12
  port candidates for Windows reserved ranges), browser-level CDP
  WebSocket, `Target.createTarget` + flattened `Target.attachToTarget`,
  `Page.navigate`, readyState polling, `Page.printToPDF`, target cleanup,
  engine process terminated.
- `cdp.rs` — minimal CDP client (raw HTTP discovery + WebSocket JSON-RPC
  over tungstenite; no browser, no Node, no TLS dep needed for ws://).
- `--extract contacts` for fetch: emails and social/profile links from a
  page, as JSON.
- **Session pool** (`crawl --sessions workers.json`, also on the MCP crawl
  tool): worker identities (proxy/user-agent/timezone/storage-dir/stealth)
  rotated round-robin. Storage-dir gives each worker an isolated cookie
  jar via the engine's `--storage-dir`.
- **Pagination walker**: `crawl --follow "a[rel=next]"` asks each page for
  the next-page link and queues it with priority.
- **crawl-delay from robots.txt**: raw robots.txt regex-parsed, raises the
  per-host pacing floor.
- **Change tracking**: pages content-hashed; re-crawls skip rewriting
  unchanged pages. `--no-track-changes` disables.
- **`obscrawl llms <url>`**: local llms.txt generator (map + page
  summaries, no cloud calls).

### Decisions

- The CDP client is deliberately minimal (no TLS features, no event
  queue): it speaks only the handful of domains ObsCrawl needs. Deeper
  automation belongs to `obscura serve` + upstream CDP clients
  (Puppeteer/Playwright connect natively).

## 0.8.0 — 2026-12-07

Automation sessions, pagination, change tracking, contacts, llms.txt and
RAG-pack: the parser-farm feature set.

### Added

- **Session pool** (`crawl --sessions workers.json`, also on the MCP crawl
  tool): each entry is a worker identity, proxy, user-agent, timezone,
  storage-dir (isolated cookie jar) and stealth, rotated round-robin
  across workers. 20 threads look like 20 different visitors for ~1 GB of
  RAM instead of a Chrome farm.
- **Pagination walker**: `crawl --follow "a[rel=next]"` asks each page for
  the next-page link (one sync eval) and queues it with priority.
- **crawl-delay from robots.txt**: the raw robots.txt is regex-parsed for
  `Crawl-delay` and raises the per-host pacing floor (our parser crate
  hides it, the text still has it).
- **Change tracking**: pages are content-hashed; re-crawls into the same
  `--out` skip rewriting pages whose hash is unchanged. Disable with
  `--no-track-changes`.
- **`fetch --extract contacts`**: emails and social/profile links from a
  page, as JSON.
- **`obscrawl llms <url>`**: local llms.txt generator (site map + page
  summaries, heuristic, no cloud calls).
- **`obscrawl pack <dir>`**: zip a crawl output directory (Markdown +
  index.json) for RAG ingestion or archiving.

## 0.7.0 — 2026-12-07

Timezone support for session pools: the automation-sessions roadmap item
"stealth with timezones" is now possible on Linux hosts through the
engine's own `OBSCURA_TIMEZONE` mechanism.

### Added

- **`--timezone <tz>`** on fetch, scrape, crawl, screenshot, act, and the
  MCP/serve tool schemas: sets `OBSCURA_TIMEZONE` for the engine process
  (V8/ICU pick it up for `Date` and `Intl`). Effective on Linux hosts;
  on Windows the engine's ICU reads the system timezone and the flag is a
  no-op (upstream limitation, documented). Verified: the flag reaches the
  engine process on every call.
- Engine on the reference machine was upgraded to the latest upstream
  release build, which ships `OBSCURA_TIMEZONE` support, the profiles
  fingerprint-rotation module, and `webdriver` build feature.

## 0.6.0 — 2026-12-07

Antibot escalation ladder and proxy support: the answer to walls that
plain fetches cannot pass.

### Added

- **Escalation ladder in the smart fetch.** When a dump is thin or looks
  like a block/stub page (marker check, gated on dumps under 6000 chars
  so articles about captchas never false-positive), the page is retried
  with the engine's stealth mode, then with stealth plus the adaptive
  settle. Levels are logged to stderr. Normal fast pages never trigger it.
- **`--proxy <url>`** on fetch, scrape, crawl, map-adjacent tools,
  screenshot, act, and the MCP/serve tool schemas: engine-level proxy
  (http/socks) for every request. Verified live: the flag reaches the
  engine (a dead proxy produces the engine's own tunnel error).
- 29 tests (block-page detection fixtures: HN rate-limit stub, Cloudflare
  "just a moment" page, size-gate protection for topical articles).
- Version sync restored: the `v0.5.1` tag was cut from a commit whose
  Cargo version still read 0.5.0.

### Decisions

- What the ladder does NOT include: a built-in proxy pool, captcha
  solving, a browser farm. Those live in Firecrawl's closed-source cloud
  (Fire-engine). ObsCrawl's stance: stealth + escalation + user-supplied
  proxies, documented openly in the README antibot section.

## 0.5.1 — 2026-12-07

Automatic main-content detection for `fetch` — the Firecrawl
"onlyMainContent" analog, closed without an HTML parser in the CLI.

### Added

- **`fetch --main-content`.** One sync engine eval probes 17 common
  content containers (`article`, `.entry-content`, `main`, `[role=main]`,
  `#mw-content-text`, `.mw-parser-output`, ...) by visible text length,
  then refines downwards (a descendant holding most of the text wins) and
  re-fetches the dump with `--selector <winner>`. Guards: winner must be
  500+ chars and not cover ~the whole page (wrapper), probe output is
  validated against the candidate list (injected junk is refused), and a
  "none" result falls back to the full page. An explicit `--selector`
  always wins; the MCP fetch tool exposes `main_content` too.
- Costs and limits (documented): the probe is a second engine call (~one
  page load), and the size win depends on the site — pages that are
  mostly article text shrink little, nav-heavy pages shrink a lot. The
  probe is sync-only JS, enforced by a test.

## 0.5.0 — 2026-12-07

`serve`: a local HTTP control API over the same tools the MCP server and
the CLI expose.

### Added

- **`obscrawl serve`** — binds `127.0.0.1:8090` by default, refuses
  non-loopback hosts without `--allow-remote` (the API has no
  authentication). Endpoints: `GET /health`, `GET /` (endpoint list), and
  `POST /v1/<tool>` for fetch, scrape, crawl, map, screenshot, act —
  request bodies use the MCP tool arguments; responses are
  `{"ok":true,"result":...}` / `{"ok":false,"error":...}`. Tool dispatch
  is shared with the MCP server (one implementation, two transports).
  Worker threads configurable via `--workers`.
- CI is green again: the MCP unknown-tool test was environment-dependent
  (it resolved the engine before validating the tool name and failed on
  machines without obscura). Tool-name validation now happens first, and
  the fix is enforced by the test itself.

### Decisions

- The HTTP API is a **control API, not a scraping path**: it binds
  loopback by default, refuses remote binds without an explicit flag, and
  every web request still goes through the obscura engine. The
  "no network stack" rule covers scraping traffic; a local control
  channel is a different thing and is now explicitly documented as such.
- tiny_http (MIT/Apache) was added as the only server dependency: a
  ~100-line local API did not justify hand-rolling HTTP parsing.

## 0.4.0 — 2026-12-07

Search removed (breaking, pre-1.0): live probing showed no reliable
keyless general-web search backend exists for engine fingerprints today.

### Removed

- The `search` command and the MCP `search` tool (introduced in 0.3.0).
  Probed live through the engine: DuckDuckGo (html + lite) throttles
  engine fingerprints even in stealth mode; the public Marginalia and
  4get APIs did not answer; searx.be served a captcha and has JSON
  disabled; Mojeek served an empty shell and gates results behind its
  keyed API. Only the Wikipedia backend worked — not enough to justify a
  half-feature. The parsing code lives in git history (`v0.3.0`).

### Planned

- Search returns via a **self-hosted SearXNG backend** (`search --backend
  searxng --searx-url http://localhost:8080`): your own instance means no
  captcha, no keys, full general-web coverage via meta-search. One Docker
  container on the user's side.

## 0.3.0 — 2026-12-07

Keyless web search: the first feature that needs no search-provider
account at all.

### Added

- **`obscrawl search "query"`** with pluggable backends:
  - `wikipedia` (default): the MediaWiki search API, keyless and reliable;
    returns title, URL (wiki link with encoded parens/spaces) and snippet
    (markup stripped).
  - `ddg`: general web via the DuckDuckGo HTML/lite endpoints, rendered
    through the engine. Best-effort: DuckDuckGo's bot detection throttles
    engine fingerprints, so it can legitimately return nothing; `--stealth`
    is forced for this backend. Documented as such, not hidden.
  - `--site <domain>` filter, `--json` output, MCP tool `search` exposed
    with backend/limit parameters.

## 0.2.4 — 2026-12-07

Follow-ups from the second independent audit (verdict: publishable, 8/10).

### Fixed

- **MCP `act` screenshot path guard** — `..` escapes are rejected like on
  the other tools (the first audit's "MCP path guards" promise is now
  closed for every tool).
- **robots.txt fetch moved out of the cache mutex** — a slow robots.txt on
  one host no longer stalls workers heading to other hosts.
- **robots rules are parsed for the same user-agent the file was fetched
  with** (previously rules were always parsed for `ObsCrawl` even when a
  custom `--user-agent` did the fetching).

## 0.2.3 — 2026-12-07

Hardening release from an independent audit, plus the end of the shim
bridge.

### Removed

- The firecrawl-local bridge, everywhere. `contrib/firecrawl-local-shim/`
  is gone from the repo, the shim install in `D:\bin\obscura\shim` is
  deleted, and the harness scrape plugin config is back to Chrome
  auto-detection. The bridge served its purpose (it proved Obscura can
  stand in for Chromium, which led to ObsCrawl); the product now stands on
  its own and no README, pitch, or feature table mentions the shim.

### Fixed

- **`file://` reads blocked.** Only http(s) URLs pass the gate now (fetch,
  scrape, crawl, map, screenshot, act, MCP). Verified:
  `fetch file:///C:/Windows/win.ini` is refused before the engine runs.
- **`--` before engine positional arguments** in every spawn, so a URL
  like `-x` can never be parsed as a flag.
- **Crawl limit honored exactly.** Batches are capped by the remaining
  budget and files are written by the main loop after the limit check, so
  there are no orphan files beyond index.json. Query-pagination slug
  collisions are gone (the query is part of the slug) and file claims are
  atomic (`create_new`, no TOCTOU). Verified: `--limit 5` produces exactly
  5 files and 5 index records.
- **Link frontier keeps wiki-style URLs.** The Markdown link regex allows
  one level of balanced parentheses (`/wiki/Python_(programming_language)`
  used to be truncated at the paren, silently losing ~10% of links on
  wiki-like sites), and fenced code blocks are stripped before extraction.
- **UTF-8-safe stderr tail.** The old byte-boundary slice could panic
  mid-character; a panic there would poison the robots cache and cascade
  through the whole crawl.
- **robots.txt fetched with the ObsCrawl user-agent and the start URL's
  scheme** (previously the engine's default UA, always https).
- **Real per-host pacing.** `--delay` now genuinely spaces requests to one
  host at least that far apart. The old code slept per worker, which did
  nothing at concurrency > 1; an interim slot-reservation rewrite could
  self-extend a worker's wait forever (live hang, caught by the
  verification runs) and was replaced by a reserve-once design.
- `doctor` no longer hangs on a stuck engine (3 s cap on `--version`);
  engine scrape failures surface as errors instead of `std::process::exit`;
  MCP `initialize` echoes only plausible protocol dates; MCP crawl/screenshot
  reject parent-directory escapes in write paths.

### Added

- **`--format firecrawl-json`** for fetch, scrape, and the MCP tools: a
  Firecrawl-v1-shaped envelope (`success` / `data.markdown` /
  `data.metadata`) so tooling written against Firecrawl reads ObsCrawl
  output unchanged. Values we cannot know (title, real status code) are
  `null`, not invented.
- Raw scale-run numbers committed to `bench/results-scale.csv`.

### Decisions

- The 1000-char "thin dump" threshold stays (content-blind by design):
  genuinely tiny pages pay a second engine call, and a JS shell above the
  threshold with late-rendered content remains a documented blind spot of
  fast-first — use `--wait` or `act` when in doubt.

## 0.2.2 — 2026-12-07

Speed release: close the gap on server-rendered sites without a manual
flag, and document the at-scale RAM story with measurements.

### Added

- **Smart Markdown fetch ("fast-first").** The default path for `fetch`,
  `crawl`, and the MCP tools returns each page right after its load event,
  then re-requests with the engine's adaptive settle only when the fast
  dump is thin (under 1000 chars, the signature of content that renders
  after load). Server-rendered sites pay the fast price: Wikipedia fetch
  dropped from 4.5 s to 2.7 s at equal content, and JS pages keep their
  content at the cost of a second call. An explicit `--wait` still
  overrides the whole strategy.
- At-scale crawl numbers in BENCHMARKS.md: 20 pages at concurrency 10
  (ObsCrawl 9.5 s / 384 MB vs firecrawl-local+Chrome 12.4 s / 871 MB), and
  ObsCrawl pushed to concurrency 20 (7.8 s / 758 MB, faster and lighter
  than the competitor at half the parallelism).

## 0.2.1 — 2026-12-07

Crawl-throughput release: profiling v0.2.0 against firecrawl-local+Chrome
showed engine-spawn overhead dominating crawl time (two spawns per page).

### Changed

- **Single-call crawl.** The link frontier is now extracted from each
  page's cleaned Markdown (links are already absolute there; `![alt](url)`
  images and `#anchors` are skipped) instead of a second `links` engine
  call. One engine spawn per page instead of two: a 5-page crawl of
  quotes.toscrape.com dropped from 9.2 s to ~6.0 s (firecrawl-local+Chrome:
  7.0–7.5 s), with proportionally lower RAM. Supersedes the 0.1.0
  two-call decision. Revisit again if Markdown-only frontiers prove too
  narrow: links that exist only in JS-built navigation are not in the
  dump (sitemap `map` still covers those sites).
- Crawl default concurrency 4 → 6.

### Added

- `--wait <s>` on `fetch` — fixed post-load settle override. Default stays
  the engine's adaptive settle (returns when the page goes quiet, up to
  5 s), which measured fastest on already-fast pages; a fixed 0–1 s wins
  on heavy pages (Wikipedia fetch: 4.5 s → 2.7 s at `--wait 0`, same
  content on the test pages).

### Decisions

- No fixed wait by default anywhere: adaptive returns early on quiet pages
  and beat every fixed value we measured on fast sites; the flag exists for
  heavy pages and throughput tuning of `crawl` (`crawl --wait 0` is the
  documented fast-and-loose mode).
- Frontier from Markdown loses JS-only navigation links by design; `map`
  (sitemap + homepage) is the completeness tool, `crawl` is the throughput
  tool.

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
