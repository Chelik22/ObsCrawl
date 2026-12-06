# ObsCrawl pitch

*Читать по-русски: [PITCH.ru.md](PITCH.ru.md)*

## One-liner

**ObsCrawl turns websites into clean Markdown for AI — crawling, actions,
screenshots, and an MCP server — on a 2 MB Rust binary over an ultra-light
headless browser. No Chrome, no cloud, no accounts. MIT.**

## Elevator (30 seconds)

ObsCrawl is a Firecrawl-style CLI for AI agents: give it a URL, get clean
Markdown. Give it a site, get one Markdown file per page plus an index.
It renders JavaScript — but not through Chrome: everything runs on the
Obscura engine (Rust + embedded V8), which idles at tens of megabytes, not
hundreds. Agents can drive it directly over MCP (fetch, scrape, crawl, map,
screenshot, act), including in-page actions like clicking a cookie banner
or scrolling a lazy list, with a screenshot of the result. Nothing leaves
your machine, and the whole thing is MIT-licensed original code.

## The three questions you will get

**"There's already Firecrawl — why this?"**
Firecrawl is AGPL and its local build still reaches for Chrome and for its
cloud (search, blocked-page fallback). ObsCrawl is MIT original code, runs
on the Obscura engine with no Chrome at all, and has zero cloud calls —
nothing leaves the machine. Use Firecrawl when you want its ecosystem; use
ObsCrawl when you want a lean, embeddable, fully-local crawler.

**"Why not just curl / requests?"**
curl doesn't render JavaScript and gives you raw HTML, not clean Markdown.
ObsCrawl renders pages in a real browser engine and returns LLM-ready
Markdown, respects robots.txt, reads sitemaps, and can crawl a whole site
with politeness delays — one command each.

**"Why not just use Obscura directly?"**
Obscura is the motor: fetch, scrape, serve. ObsCrawl is the autopilot on
top: crawl queues with depth and filters, robots.txt, sitemap mapping,
Markdown cleanup, per-page files with an index, screenshots, in-page
actions, and an MCP server — the parts that make it a tool rather than a
primitive.

## Proof in one screen

```bash
obscrawl fetch https://quotes.toscrape.com/js/          # JS page → Markdown
obscrawl crawl https://quotes.toscrape.com --limit 50   # site → files + index.json
obscrawl act https://example.com --action "click:#consent" \
  --action "wait:500" --action "scroll:bottom" \
  --screenshot after.png                                # interactions + PNG
obscrawl mcp                                            # agent tools over stdio
```

- Release binary: ~2 MB, `cargo install`-able
- Engine RAM: tens of MB (vs hundreds for Chrome)
- Tests: `cargo test`, CI on Linux and Windows
- License: MIT; engine: Obscura (Apache-2.0), wrapped as a binary, not
  modified

## Positioning line for the README badge row

*Firecrawl-style crawling on the Obscura engine — inspired by Firecrawl,
not affiliated; built for AI agents, fully local, MIT.*
