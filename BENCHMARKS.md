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
  installed Google Chrome). Both produce full-page output to a file.
- **Sites.** Two sweeps on the same day. Run 2 (the headline tables) uses
  popular sites: Hacker News front page, Habr feed, English Wikipedia
  "Web scraping", GitHub Trending, plus quotes.toscrape.com/js/ as a
  JS-render control. Run 1 also tried lobste.rs and old.reddit.com
  (dropped afterwards, see notes).
- **Timing.** Wall clock from process start to exit, output written to
  disk. One warm-up run per tool (example.com) is discarded; each site is
  fetched twice, the tables show both runs.
- **RAM.** Working set summed across the tool's process family
  (`obscrawl` + `obscura` + `obscura-worker` vs `firecrawl-local` +
  `chrome`), sampled every 200 ms, peak reported. Only processes whose PID
  was not present before the run are counted, so an already-open Chrome
  window does not pollute the numbers. `idle` is the sum still alive 1.5 s
  after exit (it was 0 for both tools on every run).
- **Crawl test.** `quotes.toscrape.com --limit 5` for both, one run each
  per sweep. Kept on quotes because it is small, robots-friendly and
  designed for scraping tests; Habr's robots.txt and bot walls would make
  a crawl comparison meaningless.
- Both CLIs are thin orchestrators: the network/rendering is done by their
  respective engines (Obscura vs Chrome), which is exactly what the RAM
  numbers reflect.

## Results

### Run 2, 2026-12-07: popular sites, ObsCrawl 0.2.1

Warm runs, both fetches shown (`time = wall to full output`,
`peak = max summed working set`). Output sizes: ObsCrawl got real pages on
every site; firecrawl-local got a rate-limit stub on Hacker News and
timed out on Habr.

**Fetch, one page:**

| Site | ObsCrawl | firecrawl-local + Chrome | Output (ObsCrawl / firecrawl) |
|---|---|---|---|
| Hacker News front | **2.11 s, 2.14 s / 43 MB** | 2.98 s, 3.03 s / 552 MB (rate-limited stub) | 10 KB / 0.3 KB |
| Habr feed | **10.4 s, 13.1 s / 250–280 MB** | **failed twice**: exit 1 at 30 s timeout, 1.0–1.1 GB peak | 52 KB / none |
| Wikipedia "Web scraping" | 4.48 s, 4.50 s / 115–116 MB | **3.09 s, 3.23 s / 613 MB** | 60 KB / 53 KB |
| GitHub Trending | 4.50 s, 5.78 s / 129 MB | **3.53 s, 3.54 s / 656–669 MB** | 94 KB / 78 KB |
| quotes.toscrape.com/js/ (JS render) | **2.38 s, 2.55 s / 43 MB** | 3.88 s, 4.18 s / 569–584 MB | 1.7 KB / 1.6 KB |

Wikipedia and GitHub are the two sites where Firecrawl's default is
faster. `fetch --wait 0` closes Wikipedia (2.68 s measured, same content);
GitHub's gap is navigation cost, not settle time.

**Crawl, `quotes.toscrape.com --limit 5` (ObsCrawl 0.2.1 single-call crawl):**

| Tool | Time | Peak RAM |
|---|---|---|
| ObsCrawl | **5.33 s** | **231 MB** |
| firecrawl-local + Chrome | 6.68 s | 744 MB |

**Headline:** RAM is 2.5 to 13 times lower on every single task. ObsCrawl
is faster on Hacker News, Habr, the JS render control, and the crawl; it
is the only one of the two that could fetch Habr at all. Firecrawl wins
Wikipedia and GitHub by about a second with default settings.

### Run 1, 2026-12-07: first sweep, ObsCrawl 0.2.0

Kept for history; ran against lobste.rs and old.reddit.com before the
single-call crawl change. Numbers from that sweep: crawl 9.19 s / 156 MB
vs 7.50 s / 750 MB (two engine calls per page back then; fixed by 0.2.1),
lobste.rs fetch 2.35 s / 50 MB vs 3.05 s / 574 MB. old.reddit.com served
walls to both tools (a tracking-pixel stub to ObsCrawl, a login page to
Chrome), so it was dropped from run 2. Raw CSV of run 1 was overwritten by
run 2; per-run logs live in `bench/out/`.

## Notes and caveats

- **Habr is the reliability headline.** firecrawl-local + Chrome hit its
  30 s timeout on both Habr runs (exit 1, no output, 1.0–1.1 GB peak).
  ObsCrawl fetched the real 52 KB feed twice (10.4 s, 13.1 s). Whatever the
  cause (Chromium navigation cost on a heavy page), the practical result
  stands: one tool delivered, the other did not.
- **Hacker News rate-limits the Chrome fingerprint.** Every firecrawl-local
  HN run in both sweeps (five of five) received the 264-byte "Sorry, we're
  not able to serve your requests this quickly" stub, including runs
  minutes apart. ObsCrawl's own runs were never limited. Its HN row is
  therefore the cost of loading a stub, not a real page.
- **Reddit was dropped after run 1.** old.reddit.com served walls to both
  tools (a tracking-pixel stub to ObsCrawl, a login page to Chrome), so
  there was nothing to compare. Which fingerprint a site accepts is an
  engine property and changes site by site.
- **Wikipedia is where Firecrawl's default is faster** (3.1 s vs 4.5 s):
  Obscura's adaptive settle waits up to 5 s for the page to go quiet, and
  Wikipedia keeps loading resources. `fetch --wait 0` measured 2.68 s with
  the same content; GitHub's smaller gap is navigation cost, not settle.
- **Run 2 crawl file counts are not comparable** (the crawl output
  directories were reused across sweeps, so saved-file listings mix runs).
  Times and RAM are fresh processes and are valid.
- Run 2 fixed the run 1 harness artifact where `ExitCode` read back as
  null (the script now caches the process handle). Every run 2 fetch
  exited 0 except the two firecrawl-local Habr timeouts, which are
  reported as failures above.

## Reading the numbers

- ObsCrawl's `idle = 0` and `left = 0` show the engine exits fully after
  each one-shot fetch; the same is expected from firecrawl-local unless
  Chrome lingers.
- JS-render control matters most: it exercises the actual rendering stack
  (V8 in Obscura vs full Chrome).
- Sites that bot-block headless browsers may differ between engines; any
  failure is recorded as `ok=False` with the stderr tail kept in
  `bench/out/*.err.txt`.
