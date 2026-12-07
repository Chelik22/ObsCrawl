# ObsCrawl

*Read this in Russian: [README.ru.md](README.ru.md)*

ObsCrawl is a CLI and local automation tool that combines the fast, low-RAM Rust browser [Obscura](https://github.com/h4ckf0r0day/obscura) (embedded V8, full JavaScript rendering) with the feature set of Firecrawl (`fetch`, `scrape`, `crawl`, `map`, screenshots, page actions, an MCP server, and an HTTP control API).

Raw Obscura ships only four low-level commands (`fetch`, `scrape`, `serve`, `mcp`) and leaves out crawl queues, `robots.txt`, sitemaps, and Markdown cleanup. Firecrawl has those workflows, but its rendered mode spawns Chromium and eats 550 MB to 1.1 GB of RAM per task. ObsCrawl keeps the crawling workflow on top of Obscura: you get JavaScript rendering and Firecrawl-style commands in a single binary (MIT, local-only, nothing leaves your machine).

## Benchmarks and limits

Measured on Windows 11 (2026-12-07) comparing `obscrawl` (release build, Obscura 0.2.8) against `firecrawl-local` 0.1.1 with Chrome (`--browser always`). Full method and raw logs live in [BENCHMARKS.md](BENCHMARKS.md), [bench/results.csv](bench/results.csv), and [bench/results-scale.csv](bench/results-scale.csv).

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

At concurrency 20, ObsCrawl finishes 20 pages faster and uses less RAM than `firecrawl-local` + Chrome at concurrency 10. Peak RAM across these tasks is 2.3x to 13x lower.

What these numbers do not hide:

- **Static fetch beats any browser on server-rendered HTML.** `firecrawl-local --browser never` fetched Habr in 1.29 s at 22 MB because Habr ships HTML from the server. Rendered benchmarks matter when a page relies on JavaScript.
- **Engine navigation cost.** GitHub Trending was 0.5 s faster in Chrome because of Obscura's navigation time, not settle delay.
- **Bot walls affect both engines.** In Run 1, `old.reddit.com` blocked both tools (a tracking-pixel stub for ObsCrawl, a login wall for Chrome). In Run 3, Hacker News served a 264-byte rate-limit stub to Chrome on half its runs even when Chrome ran first after 45 to 60 s cooldowns, while ObsCrawl got the real page 4 out of 4 times.
- **Keyless web search does not work reliably.** Live probing in v0.4.0 showed DuckDuckGo throttling engine fingerprints even in `--stealth` mode, Marginalia and 4get public APIs unreachable, `searx.be` serving captchas, and Mojeek requiring a key. The `search` command was removed in 0.4.0 and will return via a self-hosted SearXNG backend.
- **JS-only navigation is invisible to `crawl`.** The crawler extracts links from Markdown dumps, so links created only inside JS menus are skipped. Run `obscrawl map` when URL completeness matters.

## Install

ObsCrawl requires Rust 1.80+ and the [Obscura engine](https://github.com/h4ckf0r0day/obscura/releases) (v0.2.8 or newer).

**One engine download covers both modes.** Grab the `-stealth` archive
from Obscura releases (it includes the full rendering engine plus the
stealth transport). Plain (non-stealth) requests are the same binary run
without `--stealth`, so there is no second browser to install: every
ObsCrawl command and the antibot escalation ladder switch modes with the
flag at runtime.

Install from crates.io:

```bash
cargo install obscrawl
```

Build and install from source:

```bash
git clone https://github.com/Chelik22/ObsCrawl
cd ObsCrawl
cargo install --path .
# Or build a stripped size-optimized binary into target/release/:
cargo build --release
```

Prebuilt release archives are not live yet; `cargo install obscrawl`
already works from crates.io.

ObsCrawl locates the `obscura` binary in this exact order:

1. `--engine <path>` (or `-e <path>`) global flag
2. `OBSCURA_BIN` environment variable
3. Well-known paths: `D:\bin\obscura\obscura.exe`, `/usr/local/bin/obscura`, `/usr/bin/obscura`
4. `PATH` (`obscura.exe` or `obscura`)

Verify your setup:

```bash
obscrawl doctor
```

`doctor` prints the resolved engine path, its `--version` output (capped at 3 seconds so a hung binary cannot block), and the current `OBSCURA_BIN` value.

## Quick start

```bash
# Check engine discovery and version
obscrawl doctor

# Fetch a JavaScript-rendered page as clean Markdown
obscrawl fetch https://quotes.toscrape.com/js/

# Fetch in Firecrawl-v1-shaped JSON
obscrawl fetch https://example.com --format firecrawl-json

# Crawl up to 50 pages into ./my-out (per-page .md files + index.json)
obscrawl crawl https://quotes.toscrape.com --limit 50 --out my-out

# Discover URLs from sitemap.xml and homepage links
obscrawl map https://quotes.toscrape.com

# Capture a full-page PNG
obscrawl screenshot https://example.com -o page.png

# Click a button, wait 500 ms, scroll down, and take a screenshot
obscrawl act https://example.com \
  --action "click:#cookie-accept" \
  --action "wait:500" \
  --action "scroll:bottom" \
  --screenshot after.png
```

## Commands

Global flag for every command: `--engine <path>` (`-e <path>`).

| Command | Purpose | Flags and defaults (from `src/main.rs`) |
|---|---|---|
| `obscrawl fetch <url>` | Fetch one URL and write a dump or eval result | `--format markdown\|html\|text\|links\|assets\|original\|firecrawl-json` (default `markdown`), `--eval <js>`, `--selector <css>`, `--main-content` (probe the article container, dump only it), `--user-agent <ua>`, `--wait <s>` (optional; omit for smart fetch), `--timeout <s>` (45), `--stealth`, `--output <file>`, `--raw` |
| `obscrawl scrape <url>...` | Scrape multiple URLs in parallel via `obscura scrape` | `--concurrency <n>` (10), `--format <fmt>` (default `json`, passed to engine), `--eval <js>`, `--timeout <s>` (45), `--stealth`, `--user-agent <ua>` |
| `obscrawl crawl <url>` | Breadth-first crawl into `<out>/<slug>.md` + `index.json` | `--limit <n>` (100), `--max-depth <n>` (3), `--concurrency <n>` (6), `--delay <ms>` (250), `--wait <s>` (optional), `--out <dir>` (`obscrawl-out`), `--include <regex>`, `--exclude <regex>`, `--entire-domain`, `--timeout <s>` (45), `--stealth`, `--user-agent <ua>`, `--ignore-robots` |
| `obscrawl map <url>` | List URLs from `sitemap.xml` (including sitemap index) and homepage links | `--limit <n>` (500), `--search <text>`, `--timeout <s>` (30) |
| `obscrawl screenshot <url>` | Capture a full-page PNG via Obscura | `--output <png>` / `-o` (`screenshot.png`), `--timeout <s>` (45), `--stealth`, `--user-agent <ua>` |
| `obscrawl act <url>` | Run ordered actions inside one page session | `--action click:<css>\|scroll:<px\|bottom>\|wait:<ms>\|eval:<js>` (repeatable), `--screenshot <png>`, `--timeout <s>` (45), `--stealth`, `--user-agent <ua>` |
| `obscrawl mcp` | Start MCP server over stdio (JSON-RPC 2.0) | Exposes `fetch`, `scrape`, `crawl`, `map`, `screenshot`, `act` |
| `obscrawl serve` | Start local HTTP control API | `--host` (`127.0.0.1`), `--port` (8090), `--workers` (4), `--allow-remote` |
| `obscrawl pdf <url>` | Browser-grade page-to-PDF via a live engine session | `--output <pdf>` (`page.pdf`), `--stealth`, `--user-agent`, `--proxy`, `--timeout` (45) |
| `obscrawl llms <url>` | Generate a local llms.txt (map + page summaries) | `--limit` (20), `--output` (`llms.txt`), `--stealth`, `--proxy` |
| `obscrawl doctor` | Print resolved engine path, version, and `OBSCURA_BIN` | None |

Anti-bot toolkit: `--proxy <url>` and `--timezone <tz>` (engine timezone,
effective on Linux hosts) are available on fetch, scrape, crawl,
screenshot, and act; `fetch` and `crawl` additionally escalate blocked or
thin responses through plain, stealth, and stealth-plus-settle attempts.

Note on `scrape`: the CLI `obscrawl scrape` passes arguments directly to `obscura scrape` (so `--format` defaults to `json` and accepts engine formats like `json` or `text`). The MCP and HTTP `scrape` tool runs sequentially via `fetch` inside the process, defaults to `markdown`, and also accepts `firecrawl-json`.

## MCP server for AI agents

`obscrawl mcp` speaks newline-delimited JSON-RPC 2.0 over stdio and exposes six tools: `fetch`, `scrape`, `crawl`, `map`, `screenshot`, and `act`. Progress logs go to `stderr` so `stdout` stays clean for the protocol stream. Tool failures return `isError: true` in the tool result rather than protocol errors.

Client configuration:

```json
{
  "mcpServers": {
    "obscrawl": {
      "command": "obscrawl",
      "args": ["mcp"]
    }
  }
}
```

MCP tool notes:

- `crawl` defaults to `limit: 20`, `max_depth: 2`, and `out_dir` inside the system temp directory (`obscrawl-mcp-crawl`).
- Write paths passed to `crawl` (`out_dir`), `screenshot` (`output`), and `act` (`screenshot`) reject any `..` parent-directory components.
- In `act`, `obscura fetch --eval` does not await promises. Async side effects run on the page, while `stdout` only sees synchronous returns. Pass `screenshot` to inspect the post-action state.

## Antibot: what ObsCrawl does about walls

Sites fight scrapers with captchas, rate-limit stubs, fingerprint checks
and login walls. ObsCrawl's answer is a per-page escalation ladder, not
magic:

1. **Plain fast fetch** (right after the page's load event).
2. If the dump looks like a wall (block-page markers: captchas, "unusual
   traffic", "just a moment", rate-limit stubs; small dumps only, so
   articles about captchas never false-positive) or is suspiciously thin,
   the page is **refetched in the engine's stealth mode**.
3. If that still fails, a third attempt with stealth **plus the adaptive
   settle** (up to 5 s of patience).

`--proxy <url>` passes an engine-level proxy (http/socks) to every
request; bring your own residential proxies and the ladder runs through
them. `--stealth` forces stealth from the first attempt.

What this does NOT do: there is no built-in proxy pool, no captcha
solving, no headless-browser farm. That is Firecrawl's closed-source
cloud (Fire-engine), not something a MIT CLI can ship. The difference in
practice: on HN's rate-limit stub the ladder refetches the real page, on
the Habr wall Chrome-based tools never finish while ObsCrawl renders
through, and on hard walls you supply a proxy.

## HTTP control API (`serve`)

`obscrawl serve` exposes the same six tools over HTTP. It binds `127.0.0.1:8090` by default and refuses non-loopback hosts (`127.0.0.1`, `localhost`, `::1`, `[::1]`) unless you pass `--allow-remote`, because the API has no authentication. Every web request still goes through the `obscura` binary.

Endpoints:

- `GET /health` returns `{"ok":true,"name":"obscrawl","version":"0.5.0"}`
- `GET /` returns the list of available endpoints
- `POST /v1/<tool>` dispatches `fetch`, `scrape`, `crawl`, `map`, `screenshot`, or `act` using the same JSON arguments as the MCP tool schemas

Responses return `{"ok":true,"result":"..."}` on HTTP 200, `{"ok":false,"error":"..."}` on HTTP 400 (bad JSON body), 500 (tool or engine error), or 404 (unknown route).

Example session:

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

## Agent skill

If your agent runtime reads the [Agent Skills](https://agentskills.io) format (Claude Code, Codex CLI, Cursor, Gemini CLI, Copilot, Cline, Antigravity, OpenCode), install the included [skills/obscrawl/SKILL.md](skills/obscrawl/SKILL.md):

```bash
npx skills add Chelik22/ObsCrawl --skill obscrawl -a <your-agent>
```

Or copy `skills/obscrawl/` into your runtime's skills folder. To hand the entire installation and verification task to an AI agent, give it [INSTALL-FOR-AI-AGENTS.md](INSTALL-FOR-AI-AGENTS.md).

## Crawling behaviour

- **Scope:** Stays on the same host (case-insensitive) and `http`/`https` schemes. By default it only follows paths under the start URL's path with segment-boundary checks (starting at `/docs/intro` visits `/docs/intro/guide`, not `/docs/intro-other`). Pass `--entire-domain` to crawl the whole host. `--include` and `--exclude` filter full URLs by regex (`exclude` runs first).
- **robots.txt and pacing:** Loaded per host through `obscura` (`original`, `--wait 0`) outside the cache mutex so a slow host does not stall other hosts. Rules are parsed with `texting_robots` for the same user-agent that fetched the file (`ObsCrawl` by default, or `--user-agent`). Empty, missing, or HTML responses (starting with `<`) are treated as "allow all". `--ignore-robots` skips the check. `Crawl-delay` from `robots.txt` is not honored because `texting_robots` does not expose it; per-host politeness uses `--delay` (default `250` ms) with reserve-once slot scheduling across workers.
- **Output and exact limit:** Each saved page is written to `<slug>.md` (host + sanitized path + query if present, capped at 90 characters) claimed atomically with `create_new` so parallel workers never collide. `index.json` records `generated_at`, `start`, and `pages` (`url`, `file`, `depth`). Batches are capped by remaining budget, so `--limit` is exact and no orphan `.md` files remain outside `index.json`. Progress prints to `stderr`; failed pages log `[skip]`; the command exits non-zero only if zero pages were saved.
- **Single-call architecture:** `crawl` extracts next-hop links directly from each page's cleaned Markdown (stripping fenced code blocks, ignoring Markdown images and `#` fragments, and keeping one level of balanced parentheses for wiki URLs). That cuts engine spawns from two per page to one.
- **Smart fetch:** When `--wait` is omitted on `fetch` (`markdown` or `firecrawl-json`), `crawl`, or MCP/HTTP `fetch`/`scrape`, ObsCrawl first asks Obscura with `--wait 0` right after the `load` event. If the trimmed dump has fewer than 1000 characters, it re-requests using the engine's adaptive settle (up to 5 s). Passing `--wait <s>` disables this heuristic. Note the blind spot: a JS shell that already contains 1000+ characters before client hydration finishes will not trigger the second request; pass `--wait` or use `act` in that case.

## Security and threat model

- **No own network stack:** ObsCrawl never opens sockets for scraping. Every web request, including `robots.txt` and sitemaps, runs through `obscura`, which handles transport and private-IP SSRF filtering.
- **`file://` blocked:** Obscura itself can read `file://` URLs, so ObsCrawl blocks every scheme except `http` and `https` in `ensure_http_url` before spawning the engine. A prompt-injected agent cannot turn `fetch`, `crawl`, `map`, `screenshot`, `act`, MCP, or `serve` into a local file reader.
- **Arbitrary JS in `act` and `--eval`:** Both run JavaScript you provide inside the fetched page's context. Use them only against pages you trust with that script.
- **Path and bind guards:** MCP and `serve` reject `..` components in output paths. `serve` binds `127.0.0.1` by default and refuses non-loopback addresses unless `--allow-remote` is passed.
- **Metadata honesty:** `--format firecrawl-json` returns `statusCode: null` and omits page titles because the engine dump does not expose them.

## Roadmap

Shipped:

- **0.1.0:** `fetch`, `scrape`, `crawl`, `map`, `screenshot`, `doctor`, `--engine` / `OBSCURA_BIN`.
- **0.2.0:** `mcp` stdio server, `act`, `--selector`, `--user-agent`, capture envelope on `screenshot`.
- **0.2.1:** Single-call crawl from Markdown links, default crawl concurrency 6, `fetch --wait`.
- **0.2.2:** Smart Markdown fetch (`< 1000` char re-request), 20-page scale benchmarks.
- **0.2.3:** `--format firecrawl-json`, `http(s)`-only URL gate (`file://` blocked), exact `--limit`, balanced-paren wiki links, per-host `--delay` pacing, MCP path guards.
- **0.2.4:** MCP `act` screenshot `..` guard, lock-free `robots.txt` fetch, matching UA parsing.
- **0.3.0 / 0.4.0:** Added `search` (`wikipedia` + `ddg`) in 0.3.0, removed it in 0.4.0 after live testing showed bot throttling and captchas across keyless public backends.
- **0.5.0:** `obscrawl serve` local HTTP control API (`/health`, `/`, `/v1/<tool>`), tool-name validation before engine lookup.
- **0.5.1:** `fetch --main-content` (probe eval finds the article container).
- **0.6.0:** Antibot escalation ladder (plain to stealth to stealth+settle), block-page detection, `--proxy` on every tool.
- **0.7.0:** `--timezone` (OBSCURA_TIMEZONE passthrough, effective on Linux hosts).
- **0.8.0:** Session pool (`--sessions`), pagination walker (`--follow`), crawl-delay, change tracking, contacts extraction, `llms.txt`, RAG-pack.
- **0.9.0:** `obscrawl pdf` browser-grade PDF via a minimal CDP client.

Planned:

- Self-hosted SearXNG backend (`obscrawl search --backend searxng --searx-url http://localhost:8080`).
- Batch endpoints over a persistent engine session; PDF for crawl pages (per-page PDF works today via `obscrawl pdf`).
- Table extraction (HTML tables to CSV/JSON in page V8).
- Locale emulation flag (upstream engine work).

### Automation sessions (the Playwright and Selenium analog)

For parser scripts that run many workers, the pain with Selenium/Playwright
is the browser farm: each Chromium worker costs hundreds of MB, and real
anti-bot work needs every worker to look like a different person.

Two facts change the picture. First, Obscura itself ships a **CDP
server** (`obscura serve --port 9222 --stealth`): Puppeteer and Playwright
connect to it natively (`chromium.connectOverCDP`), it implements browser
contexts (isolated cookie jars), `Network.setCookies`, request
interception, `Page.printToPDF`, and the stealth build randomizes
fingerprints (GPU, screen, canvas, audio). Second, the stealth build
already covers most of the identity list: fingerprint randomization,
tracker blocking (3,520 domains), user-agent override, proxy per process.

What that means in practice:

- **Write parser scripts the Playwright way today, zero new code**:
  `obscura serve --stealth`, then your Python/Node Playwright scripts
  `connectOverCDP` to it. Same scripts you would write for Chrome, but
  the engine is the tens-of-MB Rust browser.
- **ObsCrawl session pool** (`--sessions workers.yaml`, planned): proxy +
  user-agent + storage-dir + timezone per worker, rotated across
  `crawl`/`scrape`/`act`, so 20 threads look like 20 different visitors
  for ~1 GB of RAM.
- **Timezone** is exposed via `--timezone` (sets the engine's
  `OBSCURA_TIMEZONE`); it is effective on Linux hosts, where V8/ICU read
  the TZ environment. On Windows hosts it is currently a no-op.
- **Upstream asks** (obscura is Apache-2.0, contributions welcome):
  timezone override on Windows hosts, locale emulation, a set-cookies CLI
  flag. Forking is allowed by the license but is the last resort while
  upstream is this active.
- Honest limits today: no request interception from the CLI (CDP only),
  identity separation is per worker process or per CDP context, not per
  tab.

## Credits and license

- [Obscura](https://github.com/h4ckf0r0day/obscura): Apache-2.0 engine that performs all fetching and rendering. ObsCrawl wraps its binary without modifying or embedding it.
- [Firecrawl](https://github.com/firecrawl/firecrawl): inspired the CLI command set and `firecrawl-json` shape. No Firecrawl code was copied. ObsCrawl is not affiliated with Firecrawl ("Firecrawl" is a trademark of its owner).
- License: MIT. See [LICENSE](LICENSE).
