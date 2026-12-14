## Download

Pick the one file for your system. Each archive holds `obscrawl` and the
Obscura engine ({{OBSCURA}}): unpack and run, nothing else to install.

| Your system | File |
|---|---|
| Windows | `obscrawl-windows-x64.zip` |
| macOS with an Apple chip (M1, M2, M3, M4) | `obscrawl-macos-apple-silicon.tar.gz` |
| macOS with an Intel chip | `obscrawl-macos-intel.tar.gz` |
| Linux (most PCs and servers) | `obscrawl-linux-x64.tar.gz` |
| Linux on ARM (Raspberry Pi 4/5, ARM servers) | `obscrawl-linux-arm64.tar.gz` |

Not sure which Mac you have? Apple menu → About This Mac: "Chip" means
Apple, "Processor ... Intel" means Intel.

```bash
obscrawl doctor                                   # engine found?
obscrawl fetch https://quotes.toscrape.com/js/    # one page -> Markdown
obscrawl crawl https://quotes.toscrape.com --limit 20 --out quotes
```

Only want the CLI (you already have the engine)? `cargo install obscrawl`.

`SHA256SUMS` lists checksums for every file (`sha256sum -c SHA256SUMS
--ignore-missing`). The bundled engine is Obscura (Apache-2.0), unmodified;
its license ships as `LICENSE-OBSCURA`.

Changes in this version: see [CHANGELOG.md](https://github.com/Chelik22/ObsCrawl/blob/main/CHANGELOG.md).
