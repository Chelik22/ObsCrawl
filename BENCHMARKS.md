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

2026-12-07, warm runs, both fetches of each pair shown
(`time = wall to full Markdown on disk`, `peak = max summed working set`).

**Fetch, one page:**

| Site | ObsCrawl time | Firecrawl+Chrome time | ObsCrawl peak RAM | Firecrawl peak RAM |
|---|---|---|---|---|
| Hacker News front | **2.11 s / 2.11 s** | 3.25 s (2 rate-limited runs discarded) | **43 MB** | 570 MB |
| lobste.rs | **2.35 s / 2.59 s** | 3.05 s / 3.08 s | **50 MB** | 574 MB |
| Wikipedia "Web scraping" | 4.68 s / 4.92 s | **3.26 s / 3.30 s** | **117 MB** | 608 MB |
| quotes.toscrape.com/js/ (JS render) | **2.37 s / 2.37 s** | 3.88 s / 3.93 s | **43 MB** | 572 MB |
| old.reddit.com/r/rust (anti-bot wall, see notes) | 7.59 s / 7.89 s | 6.39 s / 6.52 s | **120 MB** | 913 MB |

**Crawl, `quotes.toscrape.com --limit 5` (5 pages saved by both):**

| Tool | Time | Peak RAM |
|---|---|---|
| ObsCrawl | 9.19 s | **156 MB** |
| Firecrawl+Chrome | **7.50 s** | 750 MB |

**Headline:** comparable speed (ObsCrawl ahead on 3 of 4 cleanly-delivered
pages, behind on Wikipedia), and peak RAM **5–13× lower** for ObsCrawl
(43–156 MB vs 550–913 MB). After every run both tools exited fully
(idle = 0, no lingering processes).

## Notes and caveats

- **HN rate-limit.** firecrawl-local's first two HN runs (and one redo)
  received Hacker News's rate-limit page (264 B: "Sorry, we're not able to
  serve your requests this quickly") because ObsCrawl had just fetched the
  same page twice. The table's firecrawl HN row is the cooled-down rerun
  that returned the real 13.8 KB page. ObsCrawl's own two runs were not
  limited.
- **Reddit is a bot-wall exhibit, not a content benchmark.** Both tools
  received walls instead of content: ObsCrawl got a tracking-pixel stub
  (84 B), Chrome got old.reddit's login-required page. Speed and RAM are
  still real measurements of loading those walls; neither tool "won"
  content. Which fingerprint a site accepts is an engine property, and it
  changes site by site.
- **Wikipedia is where Firecrawl was faster** (3.3 s vs 4.7 s): Obscura's
  adaptive settle waits up to 5 s for the page to go quiet, and Wikipedia
  keeps loading resources. This is tunable (`--wait`), not a hard ceiling.
- The `ok`/`exit` columns in the raw `results.csv` are an artifact of the
  harness (PowerShell drops `ExitCode` without a cached process handle).
  Every run was verified instead by its stderr tail and output file:
  all listed fetches saved real Markdown except the HN rate-limited runs
  and the Reddit walls, which are called out above.

## Reading the numbers

- ObsCrawl's `idle = 0` and `left = 0` show the engine exits fully after
  each one-shot fetch; the same is expected from firecrawl-local unless
  Chrome lingers.
- JS-render control matters most: it exercises the actual rendering stack
  (V8 in Obscura vs full Chrome).
- Sites that bot-block headless browsers may differ between engines; any
  failure is recorded as `ok=False` with the stderr tail kept in
  `bench/out/*.err.txt`.
