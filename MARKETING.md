# ObsCrawl marketing drafts

Ready-to-post texts for launch channels. Copy-paste as is; tweak the tone
if you like. Dates and numbers are real (from BENCHMARKS.md).

## Show HN

**Title:** Show HN: ObsCrawl — Firecrawl-style web crawling on a 2 MB Rust browser engine

**Text:**

Hi HN! We built ObsCrawl, a CLI that turns websites into clean Markdown for
AI pipelines: single pages, whole-site crawls, URL maps, screenshots,
in-page actions, an MCP server, and PDF export.

It works like Firecrawl but runs on the Obscura engine (Rust + embedded
V8) instead of Chromium: one 2 MB binary, tens of MB of RAM instead of
hundreds, zero accounts, zero cloud calls, MIT licensed.

A few things it does out of the box:

- `fetch` a page into clean Markdown (JS rendered, robots.txt respected)
- `crawl` a site with depth limits, filters, crawl-delay and per-page
  output files plus an index; re-crawls skip unchanged pages
- `search`-less by design: pair it with any search API you already have
- `act` for in-page interactions (click cookie banners, scroll lazy lists)
- `pdf` for browser-grade page capture through a live CDP session
- an MCP server so AI agents can call every command directly

Benchmarks (Windows, real sites): fetching Hacker News takes 2.1 s and
43 MB; the same task with firecrawl-local and Chrome takes 3.0 s and
552 MB. A 20-page crawl: 9.5 s and 384 MB vs 12.4 s and 871 MB. On a heavy
feed page (Habr), firecrawl-local + Chrome timed out twice while ObsCrawl
delivered the full page in 10 s.

The engine (Obscura, Apache-2.0) does all fetching and rendering; ObsCrawl
is the orchestration layer: crawl queues, robots.txt, sitemaps, Markdown
cleanup, PDF, and MCP. Both binaries are open source.

Links: GitHub repo, crates.io page. We would love feedback on the CLI
surface and the MCP tool schemas.

## Reddit r/rust

**Title:** ObsCrawl v0.8 — Firecrawl-style crawling (fetch/scrape/crawl/map/PDF/MCP) on the Obscura engine, MIT, one 2 MB binary

**Body:**

I built a CLI that turns websites into clean Markdown for AI pipelines:
single pages, whole-site crawls, URL maps, screenshots, in-page actions
(click cookie banners, scroll lazy lists), PDF export, and an MCP server
so AI agents can call everything directly.

It runs on the Obscura engine (Rust + embedded V8) instead of Chromium:
one 2 MB binary, tens of MB of RAM instead of hundreds, nothing leaves
your machine, MIT licensed. The open-source engine (Apache-2.0) does all
fetching and rendering; ObsCrawl adds the orchestration layer: crawl
queues with depth and filters, robots.txt, sitemap mapping, Markdown
cleanup, change tracking, and the MCP surface.

Numbers on real sites (Windows): Hacker News fetch 2.1 s / 43 MB vs
firecrawl-local + Chrome 3.0 s / 552 MB; 20-page crawl 9.5 s / 384 MB vs
12.4 s / 871 MB; on a heavy RU feed page (Habr), firecrawl-local + Chrome
timed out twice at 30 s while ObsCrawl delivered in 10 s.

Repo and crates.io links in the comments. Happy to answer questions about
the engine split (what Obscura does vs what ObsCrawl adds) and the CDP
client we wrote for PDF export.

## X/Twitter (короткий)

ObsCrawl: Firecrawl-style crawling on a 2 MB Rust binary. JS rendering
without Chromium (tens of MB, not hundreds), whole-site crawls, PDF
export, MCP for AI agents. MIT, fully local. Benchmarks: 20-page crawl
9.5 s / 384 MB vs 12.4 s / 871 MB with Chrome. Repo below.
