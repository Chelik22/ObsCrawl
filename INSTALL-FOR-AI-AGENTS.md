# Install prompt for AI agents: ObsCrawl skill

*English reference; hand this file to any AI agent (Claude Code, Codex CLI,
OpenCode, Cursor, Gemini CLI, Antigravity, Copilot, Cline, a DeepSeek
Harness session, etc.) and let it execute the steps below. The agent
should follow them in order and not skip verification.*

You are installing the **ObsCrawl** agent skill: it teaches you to use the
`obscrawl` CLI to turn websites into Markdown, crawl sites, take
screenshots, run in-page actions, and emit Firecrawl-v1-compatible JSON
(`--format firecrawl-json`). The
skill follows the open Agent Skills standard (a folder with `SKILL.md`).

Your goal, in one line: make `obscrawl` runnable on this machine and make
the `obscrawl` skill discoverable by your agent runtime, then PROVE both.

## Step 1. Get the skill files

Pick the first option that works:

1. **Preferred (skills CLI, installs into the right directory for your
   agent automatically):**
   ```bash
   npx skills add Chelik22/ObsCrawl --skill obscrawl -a <your-agent-name>
   ```
   Common agent names: `claude-code`, `codex`, `opencode`, `cursor`,
   `gemini`, `copilot`, `cline`, `antigravity`. If you do not know yours,
   run `npx skills list` or read your runtime docs.
2. **From a local checkout of this repo:** copy the folder
   `skills/obscrawl/` (the one containing `SKILL.md`) into your runtime's
   skills directory. Typical directories:
   - Claude Code: `~/.claude/skills/obscrawl/`
   - Codex CLI: `.agents/skills/obscrawl/` (project) or the repo root
     `.agents/skills/`
   - OpenCode: `~/.config/opencode/skills/obscrawl/` (it also reads
     `~/.claude/skills/` and `~/.agents/skills/`)
   - Cursor: `.cursor/skills/obscrawl/`
   - Gemini CLI / Copilot / Cline / Antigravity: follow their Agent Skills
     directories (same SKILL.md, no edits needed)
   - DeepSeek Harness / other harnesses: use the harness's own skills
     directory as documented in its instructions; the SKILL.md file needs
     no modification.

## Step 2. Get the binary

Check `obscrawl --version` and `obscrawl doctor`. If either fails, pick
the FIRST option that fits; options A and B need no compiler.

**A. Prebuilt bundle, CLI + engine (recommended).** One archive, nothing
else to install. Detect OS and CPU, then download the matching
`-with-engine` asset from the latest release
(https://github.com/Chelik22/ObsCrawl/releases/latest):

| OS / CPU | Asset name pattern |
|---|---|
| Windows x64 | `obscrawl-<tag>-x86_64-pc-windows-msvc-with-engine.zip` |
| Linux x64 | `obscrawl-<tag>-x86_64-unknown-linux-gnu-with-engine.tar.gz` |
| macOS arm64 | `obscrawl-<tag>-aarch64-apple-darwin-with-engine.tar.gz` |
| macOS x64 | `obscrawl-<tag>-x86_64-apple-darwin-with-engine.tar.gz` |

With the GitHub CLI:
```bash
gh release download -R Chelik22/ObsCrawl -p "*x86_64-unknown-linux-gnu-with-engine.tar.gz"
tar xzf obscrawl-*-with-engine.tar.gz      # Windows: Expand-Archive <file>.zip
```
Without it, take the asset URL from the release page and fetch it with
`curl -L -o <file> <url>`. Verify against the `.sha256` file next to the
asset. Unpack into a stable folder (for example `~/.local/share/obscrawl`
or `%LOCALAPPDATA%\obscrawl`), keep all files together (obscrawl finds the
engine in its own folder), and add that folder to the user's PATH or call
the binary by full path. On macOS, if Gatekeeper blocks the binaries:
`xattr -d com.apple.quarantine obscrawl obscura obscura-worker`.

**B. Prebuilt CLI only.** Same release, asset without `-with-engine`.
Use this when the Obscura engine is already installed (v0.2.8 or newer).
obscrawl finds it via `--engine <path>`, the `OBSCURA_BIN` environment
variable, its own folder, `/usr/local/bin` or `/usr/bin`, then `PATH`.

**C. Build from source** (Rust 1.80+, when the user wants to compile):
```bash
cargo install obscrawl                  # from crates.io
# or from a clone:
git clone https://github.com/Chelik22/ObsCrawl && cd ObsCrawl
cargo install --path .
```
Then install the engine separately: the `-stealth` archive for the OS from
https://github.com/h4ckf0r0day/obscura/releases, placed next to obscrawl,
on PATH, or referenced by `OBSCURA_BIN`.

Never substitute another browser (Chrome, Playwright) for the engine. If
no option works, stop and tell the user which step failed.

## Step 3. Verify (do not skip)

Run and confirm all of these:

```bash
obscrawl doctor                       # engine path + version printed
obscrawl --version                    # prints obscrawl 0.9.1 or newer
obscrawl fetch https://example.com --format firecrawl-json
```

Acceptance criteria:

- `doctor` names an engine and a version (not "not found").
- The fetch prints JSON with `"success": true` and a non-empty
  `data.markdown`.
- Your runtime lists the `obscrawl` skill among installed skills (check
  your runtime's skill-list command), or the SKILL.md file sits in the
  directory your runtime reads.

## Step 4. Report

Tell the user in one short block: what was installed where, which engine
version is in use, and whether all acceptance criteria passed. If anything
failed, say exactly which step failed and why. Do not mark the install
as done.

## Boundaries

- Only `http(s)` URLs work by design; `file://` is blocked. If a task
  seems to need local files, say so instead of working around it.
- `act`/`--eval` run JS in the fetched page's context; use them only on
  pages the user trusts with that script.
- Respect `--limit` and keep default politeness (`--delay` 250 ms) on
  sites you do not own.
