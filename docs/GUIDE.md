# ObsCrawl guide

The README covers install and the everyday commands. This page holds the
details: how the crawler decides what to visit, how the anti-bot ladder
works, the HTTP API, session pools, and the security model.

- [Engine discovery](#engine-discovery)
- [Crawling behaviour](#crawling-behaviour)
- [Anti-bot: what ObsCrawl does about walls](#anti-bot-what-obscrawl-does-about-walls)
- [Session pools](#session-pools)
- [MCP server details](#mcp-server-details)
- [HTTP control API (`serve`)](#http-control-api-serve)
- [Playwright / Puppeteer against the same engine](#playwright--puppeteer-against-the-same-engine)
- [Security and threat model](#security-and-threat-model)
- [Known limits](#known-limits)

## Engine discovery

ObsCrawl never talks to the network itself; it drives the `obscura`
binary. It looks for that binary in this order:

1. `--engine <path>` (or `-e <path>`) global flag
2. `OBSCURA_BIN` environment variable
3. Next to the `obscrawl` executable (`obscura` / `obscura.exe`, or an
   `obscura/` subfolder there)
4. `/usr/local/bin/obscura`, `/usr/bin/obscura` (Linux / macOS)
5. `PATH`

`obscrawl doctor` prints which one won, the engine's `--version` (capped at
3 s so a hung binary cannot block) and the current `OBSCURA_BIN`.

One engine download covers every mode: take the `-stealth` archive from
[Obscura releases](https://github.com/h4ckf0r0day/obscura/releases). Plain
requests are the same binary run without `--stealth`.

## Crawling behaviour

- **Scope.** Same host (case-insensitive), `http`/`https` only. By default
  only paths under the start URL are followed, with segment-boundary checks
  (starting at `/docs/intro` visits `/docs/intro/guide`, not
  `/docs/intro-other`). `--entire-domain` widens to the whole host.
  `--include` / `--exclude` filter full URLs by regex (`exclude` runs first).
- **robots.txt.** Loaded once per host through the engine, outside the
  cache lock, so a slow host does not stall the others. Parsed with
  `texting_robots` for the same user-agent that fetched it (`ObsCrawl` by
  default, or `--user-agent`). Empty, missing or HTML responses mean "allow
  all". `--ignore-robots` skips the check.
- **Pacing.** Per-host delay with reserve-once slot scheduling across
  workers. The effective delay is the larger of `--delay` (default 250 ms)
  and the site's `Crawl-delay`.
- **Output.** Each page becomes `<slug>.md` (host + sanitized path + query,
  capped at 90 chars), claimed atomically so parallel workers never
  collide. `index.json` records `generated_at`, `start` and `pages`
  (`url`, `file`, `depth`). `--limit` is exact; no orphan files remain
  outside the index. The command exits non-zero only if zero pages were
  saved.
- **Change tracking.** Re-crawling into the same `--out` skips rewriting
  pages whose content hash did not change. `--no-track-changes` rewrites
  everything.
- **Pagination.** `--follow "<css selector>"` treats the matched "next
  page" link as a priority hop, so paginated lists are walked in order.
- **One engine call per page.** Next-hop links come from the page's
  cleaned Markdown (fenced code stripped, images and `#` fragments
  ignored, one level of balanced parentheses kept for wiki URLs).
- **Smart fetch.** When `--wait` is omitted, ObsCrawl asks the engine for
  the page right after `load`. If the dump is under 1000 characters it
  re-requests with the engine's adaptive settle (up to 5 s). Blind spot: a
  JS shell that already has 1000+ characters before hydration will not be
  re-requested; pass `--wait` or use `act`.
- **Post-processing.** `obscrawl pack <dir>` zips a crawl output (Markdown
  + `index.json`) for RAG ingestion. `obscrawl llms <url>` builds an
  `llms.txt` from the site map and page summaries.

## Anti-bot: what ObsCrawl does about walls

A per-page escalation ladder, not magic:

1. Plain fast fetch (right after the page's load event).
2. If the dump looks like a wall (captcha markers, "unusual traffic",
   "just a moment", rate-limit stubs; only small dumps are checked, so
   articles *about* captchas do not false-positive) or is suspiciously
   thin, refetch in the engine's stealth mode.
3. If that still fails, stealth plus the adaptive settle.

`--proxy <url>` sends every request through your http/socks proxy, and the
ladder runs through it. `--stealth` starts at step 2.

Not included: a proxy pool, captcha solving, a browser farm. Those are
paid cloud services, not something a local MIT CLI can ship.

## Session pools

`crawl --sessions workers.json` (also on the MCP `crawl` tool) rotates
worker identities round-robin, one per page:

```json
[
  { "name": "de-1", "proxy": "socks5://user:pass@de.example:1080",
    "user_agent": "Mozilla/5.0 ...", "timezone": "Europe/Berlin",
    "storage_dir": "./profiles/de-1", "stealth": true },
  { "name": "us-1", "proxy": "http://us.example:8080",
    "timezone": "America/New_York", "storage_dir": "./profiles/us-1" }
]
```

Every field is optional. `storage_dir` gives the worker its own cookie
jar. `timezone` sets the engine's `OBSCURA_TIMEZONE`; it takes effect on
Linux hosts and is ignored on Windows.

## MCP server details

`obscrawl mcp` speaks newline-delimited JSON-RPC 2.0 over stdio and
exposes `fetch`, `scrape`, `crawl`, `map`, `screenshot` and `act`. Logs go
to `stderr` so `stdout` stays clean for the protocol. Tool failures come
back as `isError: true` results, not protocol errors.

- `crawl` defaults to `limit: 20`, `max_depth: 2`, and an `out_dir` in the
  system temp directory (`obscrawl-mcp-crawl`).
- Write paths (`crawl.out_dir`, `screenshot.output`, `act.screenshot`)
  reject `..` components.
- `act` runs through `obscura fetch --eval`, which does not await
  promises: async side effects happen on the page, but only synchronous
  return values reach `stdout`. Pass `screenshot` to inspect the result.
- The MCP/HTTP `scrape` tool runs sequential in-process fetches, defaults
  to `markdown` and accepts `firecrawl-json`. The CLI `obscrawl scrape`
  passes arguments straight to `obscura scrape` (default `--format json`).

## HTTP control API (`serve`)

`obscrawl serve` exposes the same six tools over HTTP on `127.0.0.1:8090`.
It refuses non-loopback hosts unless you pass `--allow-remote`, because
the API has no authentication.

- `GET /health` returns `{"ok":true,"name":"obscrawl","version":"<crate version>"}`
- `GET /` lists the endpoints
- `POST /v1/<tool>` takes the same JSON arguments as the MCP tool schemas

Responses: `{"ok":true,"result":"..."}` (200) or `{"ok":false,"error":"..."}`
(400 bad JSON, 404 unknown route, 500 tool or engine error).

```bash
obscrawl serve --port 8090
curl http://127.0.0.1:8090/health
curl -X POST http://127.0.0.1:8090/v1/fetch \
  -H "Content-Type: application/json" \
  -d '{"url":"https://example.com","format":"firecrawl-json"}'
```

## Playwright / Puppeteer against the same engine

Obscura itself ships a CDP server. If you need full scripted browsing,
run `obscura serve --port 9223 --stealth` and connect your existing
Playwright or Puppeteer scripts with `chromium.connectOverCDP`. Same
scripts you would write for Chrome, on a much lighter engine. ObsCrawl's
`pdf` command uses this channel internally.

## Security and threat model

- **No own network stack.** ObsCrawl never opens sockets for scraping.
  Every request, including `robots.txt` and sitemaps, goes through the
  engine, which also filters private-IP targets (SSRF).
- **`file://` is blocked.** The engine can read `file://` URLs, so
  ObsCrawl refuses every scheme except `http`/`https` before spawning it.
  A prompt-injected agent cannot turn any tool into a local file reader.
- **Arbitrary JS.** `act` and `--eval` run the JavaScript you give them in
  the page. Only use them on pages you trust with that script.
- **Path and bind guards.** MCP and `serve` reject `..` in output paths;
  `serve` binds to loopback unless `--allow-remote`.
- **Metadata honesty.** `--format firecrawl-json` returns
  `statusCode: null` and no page title, because the engine dump does not
  expose them.

## Known limits

- **Static HTML is faster without a browser.** On server-rendered pages a
  plain HTTP fetch wins (Habr: 1.29 s / 22 MB with `firecrawl-local
  --browser never`). A browser engine pays off when the page needs JS.
- **Bot walls still exist.** Both ObsCrawl and Chrome-based tools were
  blocked by `old.reddit.com` in testing. Bring a proxy for hard targets.
- **No keyless web search.** DuckDuckGo throttles engine fingerprints
  even in stealth, and public keyless backends were unreachable or
  captcha-gated, so `search` was removed in 0.4.0. A self-hosted SearXNG
  backend is planned.
- **JS-only navigation is invisible to `crawl`.** Links that exist only
  inside JS menus are skipped. Use `obscrawl map` when URL completeness
  matters.
- **Timezone override is Linux-only** (engine limitation on Windows).
