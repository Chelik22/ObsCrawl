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

### Run 4, 2026-12-07: smart fetch (0.2.2) and scale

Smart Markdown fetch shipped in 0.2.2: the default path returns the page
right after its load event and re-requests with the adaptive settle only
when the fast dump is thin (under 1000 chars, the signature of content
rendered after load). Content checks on the test pages: Wikipedia 60 541
chars (full page had 60 983), GitHub 75 736 = 75 736, JS control 1 803 =
1 803, Hacker News 10 085 = 10 085.

| Fetch (single page) | ObsCrawl smart | ObsCrawl old default | firecrawl+Chrome |
|---|---|---|---|
| Wikipedia "Web scraping" | **2.68 s** | 4.48 s | 3.09 s / 613 MB |
| GitHub Trending | 4.02 s | 4.62 s | **3.53 s** / 663 MB |
| quotes.toscrape.com/js/ | **2.35 s** | 2.38 s | 3.88 s / 584 MB |

Wikipedia now goes to ObsCrawl; GitHub's remaining ~0.7 s is navigation
cost inside the engine (the settle wait is already zero there), Habr is
the same story at larger scale (10.4 s smart vs 12.5 s adaptive, and
firecrawl's rendered mode cannot finish that page at all, see run 3).

**At scale: crawl of 20 pages, same site, both tools pushed:**

| Setup | Time | Peak RAM |
|---|---|---|
| ObsCrawl, concurrency 10 | 9.45 s | **384 MB** |
| firecrawl-local + Chrome, concurrency 10 | 12.39 s | 871 MB |
| ObsCrawl, concurrency 20 | **7.78 s** | 758 MB |

The scaling point: ObsCrawl at double the parallelism is still faster and
lighter than firecrawl-local+Chrome at concurrency 10. Chrome's RAM bill
scales with its worker count (a single rendered Chrome fetch of Habr
already peaked at 1.1 GB in run 2), so the gap widens as jobs get bigger.
Peak-RAM sampling window is 200 ms, so short spikes may be undershot.

### Run 3, 2026-12-07: fairness rerun of the contested cases

Two results from run 2 deserved a harder look: Hacker News (was the rate
limit caused by our own preceding requests?) and Habr (was the firecrawl
failure a crash or just a heavy page?).

**Hacker News, firecrawl runs FIRST (45 s and 60 s cooldowns before each):**

| Run | Tool | Result |
|---|---|---|
| r1 | firecrawl-local + Chrome (first, cooled down) | rate-limit stub again, 264 B |
| r1 | ObsCrawl | real page, 2.30 s / 43 MB |
| r2 | firecrawl-local + Chrome (first, cooled down) | real page, 3.07 s / 569 MB |
| r2 | ObsCrawl | real page, 2.13 s / 43 MB |

Verdict: the rate limit is tied to the Chrome fingerprint, not to our
request order. Even going first with cooldowns, firecrawl-local got the
stub on half of its runs (2 of 4 across the session). ObsCrawl delivered
the real page 4 of 4.

**Habr, three ways:**

| Setup | Result |
|---|---|
| firecrawl-local + Chrome, `--timeout 90000` | failed again at ~31 s ("the page did not finish loading in time"); the page never reaches Chrome's load event |
| firecrawl-local, `--browser never` (no Chromium, static fetch) | success: 1.29 s / 22 MB / 46 KB |
| ObsCrawl (rendered) | success: 12.43 s / 278 MB / 52 KB |

Verdict: nothing is "broken" on either side. Habr's page never stops
loading inside Chromium, so firecrawl's rendered mode cannot finish; the
same page works fine over a static fetch because it is server-rendered.
For this site firecrawl's browserless mode is the fastest option, and
ObsCrawl's value here is that its rendered fetch works at all where the
Chrome-based rendered fetch does not. On JS-only pages a static fetch
would return no content; that is where the rendered comparison applies.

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
is faster on Hacker News, Habr (rendered), the JS render control, and the
crawl; it is the only one of the two whose rendered fetch could handle
Habr. Firecrawl wins Wikipedia and GitHub by about a second with default
settings, and wins Habr if you switch it to static mode, which works
because the page is server-rendered.

### Run 1, 2026-12-07: first sweep, ObsCrawl 0.2.0

Kept for history; ran against lobste.rs and old.reddit.com before the
single-call crawl change. Numbers from that sweep: crawl 9.19 s / 156 MB
vs 7.50 s / 750 MB (two engine calls per page back then; fixed by 0.2.1),
lobste.rs fetch 2.35 s / 50 MB vs 3.05 s / 574 MB. old.reddit.com served
walls to both tools (a tracking-pixel stub to ObsCrawl, a login page to
Chrome), so it was dropped from run 2. Raw CSV of run 1 was overwritten by
run 2; per-run logs live in `bench/out/`.

## Notes and caveats

- **Habr and HN were re-verified in run 3** (see above): the HN rate limit
  follows the Chrome fingerprint even when firecrawl-local runs first with
  cooldowns, and Habr's failure mode is Chromium never reaching the page's
  load event, while the same site fetches fine in firecrawl's browserless
  static mode because the page is server-rendered.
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
