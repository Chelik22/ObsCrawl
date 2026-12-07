# Install prompt for AI agents: ObsCrawl skill

*English reference; hand this file to any AI agent (Claude Code, Codex CLI,
OpenCode, Cursor, Gemini CLI, Antigravity, Copilot, Cline, a DeepSeek
Harness session, etc.) and let it execute the steps below. The agent
should follow them in order and not skip verification.*

You are installing the **ObsCrawl** agent skill: it teaches you to use the
`obscrawl` CLI to turn websites into Markdown, crawl sites, take
screenshots, run in-page actions, and emit Firecrawl-shaped JSON. The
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

Check `obscrawl --version`. If missing:

1. Check the Obscura engine too (`obscrawl doctor` names it once ObsCrawl
   exists). The engine must be obscura v0.2.8 or newer.
2. Install ObsCrawl from this repo (Rust 1.80+):
   ```bash
   cargo install --path .
   ```
   or grab a release binary if the repo publishes them.
3. If Obscura itself is missing, tell the user to install it from the
   Obscura releases page; do not try to substitute another browser.

## Step 3. Verify (do not skip)

Run and confirm all of these:

```bash
obscrawl doctor                       # engine path + version printed
obscrawl --version                    # prints obscrawl 0.2.3 or newer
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
failed, say exactly which step failed and why — do not mark the install
as done.

## Boundaries

- Only `http(s)` URLs work by design; `file://` is blocked. If a task
  seems to need local files, say so instead of working around it.
- `act`/`--eval` run JS in the fetched page's context; use them only on
  pages the user trusts with that script.
- Respect `--limit` and keep default politeness (`--delay` 250 ms) on
  sites you do not own.
