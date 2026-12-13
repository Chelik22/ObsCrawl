## Download

**Easiest: grab the `-with-engine` archive for your system.** It contains
`obscrawl` plus the Obscura engine ({{OBSCURA}}). Unpack and run, nothing
else to install.

| System | Ready to run (CLI + engine) | CLI only |
|---|---|---|
| Windows x64 | `obscrawl-{{TAG}}-x86_64-pc-windows-msvc-with-engine.zip` | `obscrawl-{{TAG}}-x86_64-pc-windows-msvc.zip` |
| Linux x64 | `obscrawl-{{TAG}}-x86_64-unknown-linux-gnu-with-engine.tar.gz` | `obscrawl-{{TAG}}-x86_64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon | `obscrawl-{{TAG}}-aarch64-apple-darwin-with-engine.tar.gz` | `obscrawl-{{TAG}}-aarch64-apple-darwin.tar.gz` |
| macOS Intel | `obscrawl-{{TAG}}-x86_64-apple-darwin-with-engine.tar.gz` | `obscrawl-{{TAG}}-x86_64-apple-darwin.tar.gz` |

```bash
obscrawl doctor                                   # engine found?
obscrawl fetch https://quotes.toscrape.com/js/    # one page -> Markdown
obscrawl crawl https://quotes.toscrape.com --limit 20 --out quotes
```

CLI-only archives need the engine from
[Obscura releases](https://github.com/h4ckf0r0day/obscura/releases)
(next to obscrawl, on `PATH`, or via `OBSCURA_BIN`). Rust users can also
`cargo install obscrawl`.

Each archive has a `.sha256` file next to it. The bundled engine is
Obscura (Apache-2.0), unmodified; its license ships as `LICENSE-OBSCURA`.

Changes in this version: see [CHANGELOG.md](https://github.com/Chelik22/ObsCrawl/blob/main/CHANGELOG.md).
