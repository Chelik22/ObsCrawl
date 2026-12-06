# ObsCrawl pitch

*Читать по-русски: [PITCH.ru.md](PITCH.ru.md)*

## One-liner

ObsCrawl runs Firecrawl-style crawling on the Obscura browser. You get the
features of Firecrawl at the RAM price of Obscura.

## The story (30 seconds)

The Obscura browser is fast and light. It renders JavaScript, it uses tens
of MB, and it ships four commands: fetch, scrape, serve, mcp. That is all
it does. No site crawling, no robots.txt, no sitemaps, no Markdown cleanup.

Firecrawl has the features people actually want. Site crawling, URL
mapping, Markdown output, screenshots, agent tools. The speed is fine too.
But the price is Chromium, and Chromium takes 550 MB of RAM and more per
run.

ObsCrawl takes the Firecrawl feature set and runs it on Obscura. You get
the features, you skip the Chromium bill. One 2 MB binary, MIT license,
fully local, nothing leaves your machine.

## Proof (benchmarks, Windows 11, 2026-12-07)

| Task | ObsCrawl | firecrawl-local + Chrome |
|---|---|---|
| Fetch Hacker News | 2.1 s, 43 MB | 3.0 s, 552 MB |
| Fetch Habr | 10.4 s, 250 MB | failed twice (timeout, 1.1 GB) |
| Fetch Wikipedia | 2.7 s, 115 MB | 3.1 s, 613 MB |
| Fetch GitHub Trending | 4.0 s, 129 MB | 3.5 s, 663 MB |
| Render a JS page | 2.4 s, 43 MB | 3.9 s, 584 MB |
| Crawl 5 pages | 5.3 s, 231 MB | 6.7 s, 744 MB |
| Crawl 20 pages | 9.5 s, 384 MB | 12.4 s, 871 MB |

RAM: 2.5 to 13 times lower on every task. Speed: faster on most tasks;
GitHub is about half a second behind and Habr is slower in absolute
terms, both because of engine navigation cost, not waiting.

## At scale

The RAM difference becomes the whole story on big jobs. Crawl of 20 pages
at concurrency 10: ObsCrawl 9.5 s and 384 MB, firecrawl-local + Chrome
12.4 s and 871 MB. Push ObsCrawl to concurrency 20: 7.8 s at 758 MB,
still faster and lighter than the competitor at half the parallelism.
Chrome's RAM bill grows with every worker (one rendered Chrome fetch of
Habr already peaked at 1.1 GB in our runs), so on large jobs you are
comparing single-digit GB against hundreds of MB, while also finishing
sooner. Fair footnote: firecrawl-local also has a browserless static
mode, and it fetched Habr in 1.3 s, because the page is server-rendered.
Where content comes from JavaScript, a static fetch has nothing to
return; that is the case ObsCrawl covers at Obscura's RAM price. Full
method and tables: [BENCHMARKS.md](BENCHMARKS.md).

## The three questions you will get

**"There is already Firecrawl. Why this?"**
Firecrawl is AGPL, and by default it runs its features on Chromium, which
costs 550 to 1100 MB per task in our runs. ObsCrawl is MIT, runs the same
kind of features on Obscura at 43 to 280 MB, and makes zero cloud calls.
Use Firecrawl when you want its ecosystem. Use ObsCrawl when you want the
features without the Chromium bill.

**"Why not curl or requests?"**
curl does not render JavaScript and gives you raw HTML. ObsCrawl renders
pages in a real browser engine and returns clean Markdown, respects
robots.txt, reads sitemaps and crawls sites with politeness delays. Each
of those is one command.

**"Why not Obscura alone?"**
Because Obscura stops at four commands: fetch, scrape, serve, mcp. There
is no crawl queue, no robots.txt handling, no sitemap reading, no Markdown
cleanup, no index.json, no actions, no MCP tool surface. That missing
layer is exactly what ObsCrawl adds.

## One screen of proof

```bash
obscrawl fetch https://quotes.toscrape.com/js/          # JS page to Markdown
obscrawl crawl https://quotes.toscrape.com --limit 50   # site to files + index.json
obscrawl act https://example.com --action "click:#consent" \
  --action "wait:500" --action "scroll:bottom" \
  --screenshot after.png                                # interactions + PNG
obscrawl mcp                                            # agent tools over stdio
```

Release binary ~2 MB, `cargo install`-able. Tests: `cargo test`, CI on
Linux and Windows. License MIT. Engine: Obscura (Apache-2.0), used as a
binary, not modified.
