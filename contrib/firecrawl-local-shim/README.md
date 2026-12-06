# contrib/firecrawl-local-shim

*Read this in Russian: [README.ru.md](README.ru.md)*

A tiny Rust shim that lets [firecrawl-local](https://github.com/firecrawl/firecrawl)
use the [Obscura](https://github.com/h4ckf0r0day/obscura) engine as its
JavaScript-rendering browser instead of Chrome.

`FIRECRAWL_CHROME_PATH` normally points at a Chromium executable. This shim
is a stand-in executable: it ignores the Chromium-style flags firecrawl-local
passes, makes sure an `obscura serve --port 9223` process is running, prints
the `DevTools listening on ws://...` line chromiumoxide expects, and lets the
CDP session flow into Obscura.

## Build

```bash
cargo build --release
```

## Use

```bash
# Point firecrawl-local at the shim (Windows example)
set FIRECRAWL_CHROME_PATH=D:\bin\obscura\shim\target\release\obscura-chrome.exe
firecrawl-local scrape https://example.com --markdown
```

Notes:

- Port 9223 is used because 9222 collides with a Windows service reservation
  on some machines; change `PORT` in `src/main.rs` if you need another.
- The shim bypasses firecrawl-local's network-guard proxy; safety comes from
  Obscura's own SSRF protection (private-network addresses are refused).
- Chrome is not started at all — rendering runs on Obscura's Rust engine with
  V8, at a fraction of Chrome's memory.

MIT licensed, like the rest of ObsCrawl. Obscura itself is Apache-2.0 and is
not modified by this shim.
