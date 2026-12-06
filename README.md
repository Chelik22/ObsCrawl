# ObsCrawl

*Read this in Russian: [README.ru.md](README.ru.md)*

Firecrawl-style crawling on the Obscura engine.

ObsCrawl is a single Rust CLI that turns websites into clean Markdown — one
page or a whole site — by driving the
[Obscura](https://github.com/h4ckf0r0day/obscura) headless browser
(Rust + embedded V8, speaks CDP). It has **no network stack of its own**:
every byte on the wire goes through the engine binary, so transport
behaviour, SSRF protection, and stealth mode are Obscura's, not ours.

Inspired by [Firecrawl](https://github.com/firecrawl/firecrawl)'s command
surface. Not affiliated with or endorsed by Firecrawl; "Firecrawl" is a
trademark of its owner.

## Why

- JavaScript-heavy pages come back as clean Markdown — the engine renders
  them with V8 before conversion.
- One binary covers both the scraping workflows (fetch, scrape, crawl, map)
  and the browser features the engine already has (screenshots, stealth).
- The CLI is a thin orchestrator — crawl frontier, robots.txt, sitemaps,
  politeness delays — while all I/O stays in the engine. That keeps the
  dependency tree small and the release binary tiny.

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
| `obscrawl fetch <url>` | One URL as a dump | `--format markdown\|html\|text\|links\|assets\|original`, `--selector <css>`, `--eval <js>`, `--raw`, `--output <file>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl scrape <url>…` | Many URLs in parallel via engine workers | `--concurrency`, `--format json\|text`, `--eval <js>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl crawl <url>` | BFS crawl: one Markdown file per page + `index.json` | `--limit`, `--max-depth`, `--concurrency`, `--delay <ms>`, `--include <regex>`, `--exclude <regex>`, `--entire-domain`, `--ignore-robots`, `--out <dir>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl map <url>` | URL inventory from sitemap.xml (incl. sitemap index) + homepage links | `--limit`, `--search <text>`, `--timeout <s>` |
| `obscrawl screenshot <url>` | Full-page PNG via the engine's native capture | `--output <png>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl act <url>` | Scripted in-page actions, then optional screenshot | `--action click:<css>`, `--action scroll:<px\|bottom>`, `--action wait:<ms>`, `--action eval:<js>`, `--screenshot <png>`, `--stealth`, `--user-agent <ua>` |
| `obscrawl mcp` | MCP server over stdio for AI agents | exposes `fetch`, `scrape`, `crawl`, `map`, `screenshot`, `act` |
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

Tools map one-to-one to the commands above; results come back as text
content, errors as `isError` results, and `screenshot` returns the PNG
path. Example agent call: `act` with
`["click:#cookie-accept", "wait:500", "scroll:bottom"]` and a screenshot
path — the agent gets the page state after the interactions.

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

## Using ObsCrawl's engine inside firecrawl-local

`contrib/firecrawl-local-shim/` contains a tiny stand-in "Chrome"
executable: point firecrawl-local's `FIRECRAWL_CHROME_PATH` at it and its
JavaScript rendering runs on Obscura instead of Chrome — no Chromium
process, a fraction of the memory. See its README for the two-line setup.

## Roadmap

- `serve` mode: HTTP API + batch scrape over a long-lived engine session
  (also unlocks multi-step `act` round-trips through CDP, where awaited
  text results become possible)
- PDF export of pages (engine capture → PDF)
- sitemap `lastmod` support in `map` output

## Credits

- [Obscura](https://github.com/h4ckf0r0day/obscura) — the engine doing all
  the fetching and rendering. Apache-2.0. ObsCrawl wraps its binary and
  does not modify or embed it.
- [Firecrawl](https://github.com/firecrawl/firecrawl) — the CLI shape and
  vocabulary are inspired by it. No code was copied; the project is not
  affiliated with Firecrawl ("Firecrawl" is a trademark of its owner).

## License

MIT. See [LICENSE](LICENSE).
