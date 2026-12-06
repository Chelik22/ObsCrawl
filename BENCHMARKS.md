# Benchmarks: ObsCrawl (Obscura) vs Firecrawl Local (Chrome)

*Читать по-русски: [BENCHMARKS.ru.md](BENCHMARKS.ru.md)*

Informal local benchmarks, run on the author's machine (Windows 11,
Ryzen/i7-class desktop, wired connection) on 2026-12-07. Treat the numbers
as directional, not lab-grade: one machine, live public sites, cold-ish
caches. The harness script is in `bench/bench.ps1`; raw results in
`bench/results.csv`, captured Markdown in `bench/out/`.

## Method

- **Tools.** `obscrawl fetch` (release build, Obscura 0.2.8 engine) vs
  `firecrawl-local scrape --browser always` (0.1.1, spawns the machine's
  installed Google Chrome). Both produce full-page Markdown to a file.
- **Sites.** Hacker News front page (static, compact), old.reddit.com
  r/rust (forum listing), lobste.rs (forum), English Wikipedia
  "Web scraping" (heavy DOM), quotes.toscrape.com/js/ (JS-render control).
- **Timing.** Wall clock from process start to exit, output written to
  disk. One warm-up run per tool (example.com) is discarded; each site is
  fetched twice, the table shows both runs.
- **RAM.** Working set summed across the tool's process family
  (`obscrawl` + `obscura` + `obscura-worker` vs `firecrawl-local` +
  `chrome`), sampled every 200 ms, peak reported. Only processes whose PID
  was not present before the run are counted, so an already-open Chrome
  window does not pollute the numbers. `idle` is the sum still alive 1.5 s
  after exit (should be 0 for both one-shot CLIs).
- **Crawl test.** `quotes.toscrape.com --limit 5` for both, same file
  output, one run each.
- Both CLIs are thin orchestrators: the network/rendering is done by their
  respective engines (Obscura vs Chrome), which is exactly what the RAM
  numbers reflect.

## Results

(placeholder — filled from bench/results.csv)

## Reading the numbers

- ObsCrawl's `idle = 0` and `left = 0` show the engine exits fully after
  each one-shot fetch; the same is expected from firecrawl-local unless
  Chrome lingers.
- JS-render control matters most: it exercises the actual rendering stack
  (V8 in Obscura vs full Chrome).
- Sites that bot-block headless browsers may differ between engines; any
  failure is recorded as `ok=False` with the stderr tail kept in
  `bench/out/*.err.txt`.
