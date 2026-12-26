<!-- logo: put <p align="center"><img ...></p> here -->
<h1 align="center">kanban-kit</h1>

---

<p align="center"><b>See what Claude Code and Antigravity load at the start of a session, and switch it on or off.</b></p>

<p align="center">
  <a href="https://github.com/iamcaominhtien/kanban-agent-kit/releases"><img alt="release" src="https://img.shields.io/github/v/release/iamcaominhtien/kanban-agent-kit"></a>
  <a href="https://github.com/iamcaominhtien/kanban-agent-kit/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/iamcaominhtien/kanban-agent-kit/ci.yml"></a>
  <a href="https://www.npmjs.com/package/kanban-kit"><img alt="npm" src="https://img.shields.io/npm/v/kanban-kit"></a>
  <a href="https://github.com/iamcaominhtien/kanban-agent-kit/blob/main/LICENSE"><img alt="license" src="https://img.shields.io/github/license/iamcaominhtien/kanban-agent-kit"></a>
</p>

`kanban-kit` is a terminal tool (CLI and TUI) for [Claude Code](https://claude.com/claude-code) and **Antigravity** (`--agent antigravity` or `KANBAN_KIT_AGENT=antigravity`, or press `a` in the TUI).

- It shows what a session loads at the start: plugins, MCP servers, skills, agents, hooks (Antigravity), desktop-app tools and built-in tools (Claude Code).
- It switches them on or off, for you or for one project. The switch for desktop-app tools is experimental.
- It installs skills, subagents, rules and hooks (see Bundles).
- It reads your session transcripts for tokens and cost (`usage`, `app`).
- It works a [Kanban Board MCP](https://github.com/iamcaominhtien/kanban-board-mcp) board with short commands (`kb`).

> **Status:** Claude Code and Antigravity are supported (`--agent claude|antigravity`, default `claude`). Codex and other agents are planned; the bundle sources in `bundles/` are plain text so versions for them can be generated later.

## Why

- In one measured session of the Claude Code desktop app, the first request was 80,380 tokens.
- About 4 in 10 of them came from MCP servers and desktop tools: tool schemas 30%, server instructions 8%.
- The numbers come from Claude Code's own transcripts: [docs/research/06-first-request-breakdown.md](docs/research/06-first-request-breakdown.md).
- `kanban-kit` shows that cost per piece. Most of the MCP and desktop part is desktop-app tools, and their switch (a deny rule) is experimental: it is not confirmed yet to remove them ([docs/usage.md](docs/usage.md), Known limits).

## Install

```bash
npm i -g kanban-kit      # macOS (arm64, x64), Linux x64, Windows x64; needs Node 18+
npx kanban-kit tui       # or just try it, without installing
```

- If you will install a bundle that has hooks (`limit-agents`, `session-tick`; a hook is a command Claude Code runs on an event), install the kit with `npm i -g`.
  - `npx` keeps the binary in a cache it cleans, and `install` refuses to name a binary there.
- Without Node: download the archive for your system from the [releases](https://github.com/iamcaominhtien/kanban-agent-kit/releases).
- From source, in a clone of this repo with Rust installed: `cargo install --path crates/kit-cli`. A binary left in `target/` cannot be named by a hook.
- The usage window (`kanban-kit app`) is a separate program, `kanban-kit-app`. The release archives and the npm package do not ship it yet. In a clone with Rust installed, build it with `cargo build --release -p kit-app` and put it next to `kanban-kit` or on `PATH`.

## Use

```bash
kanban-kit tui                                       # the interactive screen (press `a` to switch Claude Code / Antigravity)
kanban-kit --agent antigravity status --scope user   # inspect Antigravity plugins, MCP, skills, agents, hooks
kanban-kit list --scope project                      # what is on, with estimated tokens
kanban-kit disable plugin NAME --scope project       # turn one piece off for this project (NAME from `list`; add --dry-run to see the edit)
kanban-kit usage report --by model                   # tokens and cost per model, from your transcripts
kanban-kit bundles                                   # what the kit can install
kanban-kit install lean-agents --scope user          # install a bundle for all your projects
kanban-kit autocompact default --scope user          # compact at 68% of the window (see docs/usage.md)
kanban-kit doctor                                    # check the kit's own records
```

| Command | What it does |
|---|---|
| `tui` | The interactive screen; the default when you run `kanban-kit` in a terminal |
| `list`, `status`, `context` | What is on, how many tokens a session loads at the start, and what that would be after a change |
| `enable` / `disable KIND NAME` | Plugins, MCP servers, skills, agents, connectors, desktop tools, built-in tools |
| `bundles`, `install`, `uninstall` | Skills, agents, rules and hooks the kit ships |
| `agent`, `subagent-model`, `limits` | Subagent models, deny lists and per-session caps (user or project) |
| `autocompact` | When Claude Code compacts a conversation, as a % of its window; `autocompact default` sets 68% |
| `kanban skill` / `kanban mcp`, `kb` | Work a Kanban board by skill + CLI or by MCP (`kb` needs the Kanban board app running) |
| `memory`, `doctor` | Your CLAUDE.md files; the kit's records |
| `setups`, `jobs`, `inbox` | Small reversible flows (a git hook, a job), jobs that run by themselves with a budget and a history, and an inbox of proposals the learner makes from your sessions, for you to approve one by one |
| `wiki` | A catalog of your documents, a search that ignores diacritics, and short pages a model distills from them (`wiki catalog`, `search`, `distill`, `undo`) |
| `usage` | Tokens and cost from your transcripts: `sessions`, `report`, `loaded`, `insights`, `context`, `ai` |
| `app` | Opens the usage window (`kanban-kit-app`, see Install) |

- Flags: `--scope user|project` (default project), `--shared`, `--dry-run`, `--json`, `--reformat`.
- Every command, flag and TUI key: [docs/usage.md](docs/usage.md).

## Bundles

`kanban-kit bundles` lists them. `kanban-kit install NAME --scope user` installs one for all your projects (`--shared` puts skills, agents and rules in the project's committed `.claude/` instead).

**Work the board**

- `kanban-ticket`: a skill that calls `kanban-kit kb`, instead of loading the MCP server's instructions and tool schemas.

**Keep big runs out of the main context**

- `lean-agents`: five subagents, seven skills and a rule, so work that floods the context runs in a clean one.
  - Subagents: a test runner, a test writer, a test executor, an adviser, an explorer.
  - Skills: `kk-ship`, `kk-delegate`, `kk-verify`, `kk-no-slop`, `kk-breakdown`, `kk-idea`, `kk-advisor`.
  - Whether it saves tokens is not measured: [docs/research/10-lean-agents-trials.md](docs/research/10-lean-agents-trials.md).
- `limit-agents`: hooks that cap parallel subagents per session and per model (`kanban-kit limits`). They never block your work because of their own error.

**Run by themselves**

- `session-tick`: a hook that runs when a session opens.
  - It starts your jobs that are set to run then (at most once a day each, in the background).
  - It says how many proposals wait in the inbox.
  - Nothing runs until you install it and enable a job.
- `kk-setup`: a skill you start yourself (`/kk-setup`). It turns a pain point into a setup file (a note, a git hook, a job), or says plainly that it cannot.

**Rules for how the agent works: finishing, owning, holding a position**

- Off until you install them (`kanban-kit install NAME --scope user`, or the Bundles tab). None is proven to change the agent's behaviour: [docs/research/11-finish-your-own-work.md](docs/research/11-finish-your-own-work.md).
- `finish-rule`: a rule file that tells the agent to finish in-scope work, to ask only about hard-to-undo actions, choices that are costly to undo and facts only you have, and to show evidence per requirement before it says a task is done.
- `ownership`: a rule file with one sentence that makes the agent act as owner of the codebase.
  - Anthropic reports that this changes behaviour: duplicated code is combined, extra tests and notes appear, in some runs an existing feature behaved differently, and summaries can miss small changes.
  - At user scope it applies to every project. Your instructions and rules files still come first.
- `hold-position`: a rule file that tells the agent to change its mind on evidence, not on who spoke last.
  - A doubt of yours is checked before the agent keeps or changes a choice; a decision of yours is followed.
  - A reviewer's findings are accepted, rejected or disputed with a reason, and a number comes with its source.
- `end-check`: a `Stop` hook of kind `prompt`.
  - After each reply a small model (`haiku`) reads the ending and, at most once per reply, can send the agent back if it asked permission for work already in the task or left parts of it undone.
  - Questions about saving, deleting or spending are let through.
  - In a small test of version 1.0.0 it caught 3 of 9 such endings and let 4 of 4 normal endings through.
  - It adds one model call and up to 30 seconds per reply, runs in every session at user scope (also `claude -p`), needs no `kanban-kit` binary, and is refused with `--shared`.
- `no-attribution`: a `PreToolUse` hook on `Bash` that stops Claude from signing a commit or crediting itself.
  - A `git commit`, `gh pr create|edit|merge` or `gh api .../pulls|issues...` command is refused before it runs, and Claude is told what to remove, when it has a `Co-Authored-By` or `Signed-off-by` line, a "Generated with Claude Code" line, or `-S`, `--gpg-sign`, `-s`, `--signoff`. It also reads the file named by `-F`, `--body-file` or `body=@file`.
  - A commit that git would record with Claude as author or committer, or sign with Claude's preset key, is refused too, with the command that uses your identity. Claude's cloud containers are set up that way. Your own git config and signing are left alone.
  - Text that only talks about these (`grep Co-Authored-By`, a PR note that says "the hook refuses a Co-Authored-By: trailer") is let through: only a line that starts with the trailer, or is the "Generated with" line, counts.
  - It reads the command text, not a shell: a message built in a script, an alias or a variable is not seen, nor is the message of a `git merge`, `git tag` or `gh pr comment`. Needs the `kanban-kit` binary; Claude Code only.

**Fewer test runs**

- `test-scope`: a rule file for how much to test.
  - The agent runs the tests of what it changed, none after a changelog or docs edit, and does not repeat a green run when nothing changed since.
  - The whole suite is left to CI, or run once at the end.
  - Off until you install it; not proven to change the agent's behaviour.

## Safety

- A settings write changes only the keys it needs, keeps every other byte, keeps a backup in `~/.claude/backups/kanban-kit/`, and is atomic.
- Files it did not write are never overwritten or removed. Invalid JSON and read-only files are refused.
- Claude Code rewrites `~/.claude.json` itself: a change made while `claude` runs can be overwritten.
- Windows: the tests pass in CI, but how Claude Code runs the kit's hook command there is not verified.

## Develop

- The checks CI runs on Linux and Windows for every pull request:

  ```bash
  cargo fmt --all --check
  cargo clippy --workspace --all-targets --locked -- -D warnings
  cargo clippy --workspace --locked -- -D missing_docs -D clippy::missing_docs_in_private_items
  cargo test --workspace --locked
  python3 -m pip install pillow numpy   # the Python tests need them
  python3 -m unittest discover -s tools -p 'test_*.py'
  node --test npm/kanban-kit/test/launcher.test.js
  ```

- Every function, type, field and module has a one-line doc comment; the second clippy command keeps it that way.
- If you use Claude Code here, two hooks in `.claude/settings.json` run `rustfmt` after each edit of a `.rs` file and one `cargo clippy` check when a reply that edited Rust ends. Switch them off with `KANBAN_KIT_RUST_HOOKS=0`.
- Commit and pull request rules, and the release flow: [CONTRIBUTING.md](CONTRIBUTING.md).

## More

- [docs/usage.md](docs/usage.md): full reference and how the estimates work
- [docs/research/](docs/research): measurements and design notes
- [CONTRIBUTING.md](CONTRIBUTING.md), [CHANGELOG.md](CHANGELOG.md), [LICENSE](LICENSE)
