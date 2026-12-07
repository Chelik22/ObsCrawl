# ObsCrawl

*Read this in Russian: [README.ru.md](README.ru.md)*

ObsCrawl is a project that combines the fast, low-RAM Rust browser Obscura
with the huge feature set of Firecrawl (fetch/scrape/crawl/map/screenshots/actions/MCP).
Obscura renders JavaScript with an embedded V8 engine and uses tens of MB
of RAM instead of hundreds, but by itself it ships only four commands
(fetch, scrape, serve, mcp). There are no crawl queues, no robots.txt, no
sitemaps, and no Markdown cleanup.

Firecrawl has those features and decent speed, but it runs on Chromium.
That costs 550 MB of RAM and more per run.

ObsCrawl puts the Firecrawl-style feature set on the Obscura engine. The
features stay, the RAM bill goes away: fetching Hacker News takes 2.1 s
and 43 MB instead of 3.0 s and 552 MB with firecrawl-local + Chrome, and a
20-page crawl takes 9.5 s and 384 MB instead of 12.4 s and 871 MB. One
2 MB binary. MIT. Fully local, nothing leaves your machine.

Benchmarks (method and full tables in [BENCHMARKS.md](BENCHMARKS.md)):

| Task | ObsCrawl | firecrawl-local + Chrome |
|---|---|---|
| Hacker News, front page | 2.1 s, 43 MB | 3.0 s, 552 MB |
| Wikipedia | 2.7 s, 115 MB | 3.1 s, 613 MB |
| Habr | 10.4 s, 250 MB | failed twice (timeout, 1.1 GB) |
| JS page | 2.4 s, 43 MB | 3.9 s, 584 MB |
| Crawl, 20 pages | 9.5 s, 384 MB | 12.4 s, 871 MB |

Fairness note: firecrawl-local also has a browserless static mode, and it
fetched Habr in 1.3 s, because the page is server-rendered. Pages that
need JavaScript rendering are where the numbers above apply.

ObsCrawl has no network stack of its own: every request goes through the
obscura binary, so transport and SSRF protection for network addresses are
the engine's. Two things are ObsCrawl's own guards: only `http(s)` URLs
are accepted (`file://` and other schemes are refused before the engine
runs), and `act`/`--eval` execute JavaScript you provide in the fetched
page's context, so point them only at pages you trust with that script.
Inspired by Firecrawl, not affiliated; "Firecrawl" is a trademark of its
owner.

## Install

ObsCrawl needs the [Obscura engine](https://github.com/h4ckf0r0day/obscura/releases)
(v0.2.8+) installed on the machine.

From source:

```bash
git clone https://github.com/Chelik22/ObsCrawl
cd ObsCrawl
cargo install --path .
# or a smaller release build: cargo build --release
```

From crates.io / prebuilt binaries: planned right after the first publish
(`cargo install obscrawl`, plus release archives per platform).

The engine binary is discovered in this order:

1. `--engine <path>` flag
2. `OBSCURA_BIN` environment variable
3. Well-known locations (`D:\bin\obscura\obscura.exe`,
   `/usr/local/bin/obscura`, `/usr/bin/obscura`)
4. `PATH`

Run `obscrawl doctor` to see which binary was picked and whether it answers.

## Quick start

```bash
# One JS-rendered page as Markdown
obscrawl fetch https://quotes.toscrape.com/js/

# Crawl a site section into ./obscrawl-out (per-page .md + index.json)
obscrawl crawl https://quotes.toscrape.com --limit 50 --out my-out

# List the URLs a site advertises (sitemap.xml + homepage links)
obscrawl map https://quotes.toscrape.com

# Full-page screenshot
obscrawl screenshot https://example.com -o page.png
```

## Commands

| Command | What it does | Notable flags |
|---|---|---|
| `obscrawl fetch <url>` | One URL as a dump | `--format markdown\|html\|text\|links\|assets\|original\|firecrawl-json`, `--selector <css>`, `--eval <js>`, `--wait <s>`, `--raw`, `--output <file>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl scrape <url>…` | Many URLs in parallel via engine workers | `--concurrency`, `--format json\|text\|firecrawl-json`, `--eval <js>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl crawl <url>` | BFS crawl: one Markdown file per page + `index.json`, one engine call per page | `--limit`, `--max-depth`, `--concurrency`, `--delay <ms>`, `--wait <s>`, `--include <regex>`, `--exclude <regex>`, `--entire-domain`, `--ignore-robots`, `--out <dir>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl map <url>` | URL inventory from sitemap.xml (incl. sitemap index) + homepage links | `--limit`, `--search <text>`, `--timeout <s>` |
| `obscrawl screenshot <url>` | Full-page PNG via the engine's native capture | `--output <png>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl act <url>` | Scripted in-page actions, then optional screenshot | `--action click:<css>`, `--action scroll:<px\|bottom>`, `--action wait:<ms>`, `--action eval:<js>`, `--screenshot <png>`, `--stealth`, `--user-agent <ua>` |
| `obscrawl mcp` | MCP server over stdio for AI agents | exposes `fetch`, `scrape`, `crawl`, `map`, `screenshot`, `act` |
| `obscrawl serve` | Local HTTP control API over the same tools | `--host 127.0.0.1`, `--port 8090`, `--workers`, `--allow-remote` |
| `obscrawl doctor` | Which engine is used, its version, `OBSCURA_BIN` state | — |

Global: `--engine <path>` overrides engine discovery for any command.

## Driving ObsCrawl from AI agents (MCP)

`obscrawl mcp` speaks MCP over stdio, so agents (Claude, Cursor, and any
MCP client) can call the whole command surface as tools without touching a
shell:

```json
{
  "mcpServers": {
    "obscrawl": { "command": "obscrawl", "args": ["mcp"] }
  }
}
```

Tools map to the commands above (`scrape` in the MCP server runs
sequentially in-process); results come back as text
content, errors as `isError` results, and `screenshot` returns the PNG
path. Example agent call: `act` with
`["click:#cookie-accept", "wait:500", "scroll:bottom"]` and a screenshot
path — the agent gets the page state after the interactions.

## HTTP API (serve)

`obscrawl serve` starts a local control API that wraps the same tools the
MCP server exposes. It binds `127.0.0.1` by default and refuses
non-loopback hosts without `--allow-remote` (the API has no
authentication). It is a control API, not a scraping path: every web
request still goes through the obscura engine.

```bash
obscrawl serve --port 8090

curl http://127.0.0.1:8090/health
curl -X POST http://127.0.0.1:8090/v1/map \
  -H "Content-Type: application/json" \
  -d '{"url":"https://quotes.toscrape.com","limit":3}'
curl -X POST http://127.0.0.1:8090/v1/fetch \
  -H "Content-Type: application/json" \
  -d '{"url":"https://example.com","format":"firecrawl-json"}'
```

Endpoints: `GET /health`, `GET /` (list), and `POST /v1/<tool>` for
`fetch`, `scrape`, `crawl`, `map`, `screenshot`, `act`. Request bodies use
the same arguments as the MCP tool schemas; responses are
`{"ok":true,"result":"..."}` or `{"ok":false,"error":"..."}`.

## Install as an agent skill

MCP is not the only way to teach agents ObsCrawl. The repo ships an
[Agent Skills](https://agentskills.io) skill — `skills/obscrawl/SKILL.md`
— a format read natively by Claude Code, Codex CLI, Cursor, Gemini CLI,
Copilot, Cline, Antigravity, OpenCode and others. Install it with the
skills CLI:

```bash
npx skills add Chelik22/ObsCrawl --skill obscrawl -a <your-agent>
```

or copy `skills/obscrawl/` into your runtime's skills directory. To hand
the whole setup to an AI agent as a single task, give it
[INSTALL-FOR-AI-AGENTS.md](INSTALL-FOR-AI-AGENTS.md) — it walks through
files, binary, and verification on its own.

## Crawling behaviour

- **Scope.** Same host, and by default only under the start path —
  `--entire-domain` widens to the whole host. `--include`/`--exclude` take
  full-URL regexes on top of that.
- **robots.txt.** Fetched through the engine, parsed per host with the
  `ObsCrawl` user-agent, cached for the run. A missing or non-robots body
  (404 page, HTML error) means "allow all". `--ignore-robots` skips the
  check entirely — your responsibility. Crawl-delay from robots.txt is not
  honoured (the parser we use doesn't expose it); politeness is your own
  `--delay` between same-host fetches, 250 ms by default.
- **Output.** `NNN-<slug>.md` files plus `index.json` with
  `generated_at`, `start`, and one record per page (`url`, `file`, `depth`).
  Progress goes to stderr, files go to disk, so the stream stays pipeable.
  Failed pages are skipped with a `[skip]` line; the crawl only fails hard
  if nothing at all could be saved.
- **Throughput.** One engine call per page: the next-hop links are taken
  from the page's own Markdown, so the engine spawns once per page, not
  twice. The default fetch strategy is "fast-first": the dump is taken
  right after the page's load event, and a suspiciously thin dump (JS
  content that renders after load) is re-requested in the engine's safe
  mode. Links that exist only in JS-built navigation won't be seen;
  `obscrawl map` (sitemap + homepage) is the completeness tool.
  `--wait 0..2` trades render patience for speed manually.

## Roadmap

### Search, removed in 0.4.0, returns via self-hosted SearXNG

A `search` command shipped in 0.3.0 and was removed in 0.4.0 after live
probing: every keyless general-web backend failed for engine fingerprints
(DuckDuckGo throttles them even in stealth mode, Marginalia and 4get
public APIs were unreachable, searx.be served a captcha, Mojeek gated
results behind its keyed API). The parsing code lives in git history
(`v0.3.0`). The return path: you run SearXNG locally (one Docker
container), ObsCrawl gets `search --backend searxng --searx-url
http://localhost:8080`, and meta-search results come from your own
instance with no captcha, no keys, and full general-web coverage.

### 0.3/0.4, serve and extraction

- ~~`serve` mode~~: **shipped in 0.5.0** (`obscrawl serve`, local HTTP API).
  Still planned on top of it: batch endpoints over a long-lived engine
  session and multi-step `act` round-trips through CDP, where awaited
  text results become possible.
- Search backend for a **self-hosted SearXNG instance** (see the removal
  note at the top of this section).
- Automatic main-content detection: probe common article selectors in one
  engine eval, then re-fetch with `--selector <winner>` (no HTML parser in
  ObsCrawl itself).
- Table extraction: an in-page action serializes HTML tables to
  CSV/JSON (runs in the page's V8, no parser in the CLI).
- Contact extraction from Markdown dumps: emails, phones, social links.
- crawl-delay parsing from the raw robots.txt text (our parser hides it,
  the text still has it).
- Change tracking: content-hash cache, re-crawls rewrite only pages that
  actually changed.
- Pagination walker: `crawl --follow "a[rel=next]"`.
- SearXNG search backend (self-hosted instance, see above).

### 0.5, output and packaging

- PDF export of pages (engine capture to PDF).
- `llms.txt` generator: local, heuristic (map + page titles/descriptions),
  no cloud call (Firecrawl's version is cloud-only).
- RAG-pack: one zip of Markdown files plus index for LLM ingestion.
- Full Firecrawl metadata parity (page title via engine eval) and SDK
  examples for Python/Node.

## Credits

- [Obscura](https://github.com/h4ckf0r0day/obscura) — the engine doing all
  the fetching and rendering. Apache-2.0. ObsCrawl wraps its binary and
  does not modify or embed it.
- [Firecrawl](https://github.com/firecrawl/firecrawl) — the CLI shape and
  vocabulary are inspired by it. No code was copied; the project is not
  affiliated with Firecrawl ("Firecrawl" is a trademark of its owner).

## License

MIT. See [LICENSE](LICENSE).
