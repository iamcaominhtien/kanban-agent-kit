# Changelog

Every release of kanban-kit, newest first. The versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html); the notes come from the
pull requests (see CONTRIBUTING.md).

## [0.40.1] - 2026-12-29

### Fixed

- **agents:** Wait on notifications instead of sleeping, and run slow checks once per batch ([#82](https://github.com/iamcaominhtien/kanban-agent-kit/pull/82))

  - `lean-agents` 2.16.1: `kk-ship` runs no longer sleep past the end of a test, build or CI run, and no longer wait on `pgrep -f`, which can find its own command and never end. While fixing, they run only the tests and the screen or scenario they touched; the full slow checks run at the end. Install the bundle again to get it.

## [0.40.0] - 2026-12-26

### Added

- **cli:** Set when Claude Code auto-compacts, by percentage ([#81](https://github.com/iamcaominhtien/kanban-agent-kit/pull/81))

  `kanban-kit autocompact default --scope user` makes Claude Code compact at 68% of its window. Any
  value from 1 to 100 works, `unset` removes it, and no value shows it. A project's own setting wins
  over yours, and the command says so. It has no effect in sessions that compact only at the model's
  context limit.

  With no window of your own, the percentage is of the model's context window: on a 1M model,
  outside cloud sessions, 68% is about 680k tokens, which is later than with no setting. To count from
  a smaller window, run `/autocompact 400k` in Claude Code; it is saved for the current model only, so
  repeat it for each model you use.

## [0.39.0] - 2026-12-26

### Added

- **agents:** Choose the model and effort of each piece's session to suit it ([#80](https://github.com/iamcaominhtien/kanban-agent-kit/pull/80))

  - `lean-agents` 2.16.0: when `kk-breakdown` ships a story, the AI that plans it chooses a model and an effort for each piece's session, to suit that piece, and shows them with the reason before you agree. It used to copy its own to every session. It never picks a costlier model than its own without asking you.

## [0.38.0] - 2026-12-25

### Added

- **agents:** Smaller parallel pieces, narrower tests, short pull requests and hold-position ([#66](https://github.com/iamcaominhtien/kanban-agent-kit/pull/66))

  **Shipping a ticket (`kk-ship`)**

  - States the goal in a few lines before the plan: for whom, what done means, what is not touched, how it is checked. It comes with the questions you already get, so one "ok" accepts both.
  - Tests first the cases that others depend on, then what the change affects. A project can describe its tests in `docs/testing.md`: its areas, its commands, a small standing `@smoke` set, and which findings block, may wait or are not bugs. Without the file it works as before, and the report suggests one.
  - After the test rounds, the tester can turn the main flows that passed into scripts in your project's own end-to-end tool. A script is added only when it passes three times in a row and fails when the feature is wrong. A flow that passes only sometimes is reported with its failure rate. Without `docs/testing.md` it proposes this and installs nothing.
  - Pull requests stay short: a report you can read on a phone, with the details folded. Agents no longer post test cases or test rounds as comments on a pull request. On a public repository, anyone can read those folded details. A pull request stays a draft until CI and the last checks have passed.

  **Splitting a ticket (`kk-breakdown`)**

  - Pieces are smaller and run at the same time, also when they edit the same file. A piece waits only for something it really needs from another one, and the plan shows what runs together. The story's pull request opens as a draft after the first piece is merged.
  - The coordinating session tells you in one line when a piece starts, finishes, is blocked or is restarted, without being asked. It checks all pieces every 10 minutes. If a piece needs a permission or a sign-in from you, it gives you the link.
  - It no longer creates a `kk/KEY-slug` branch for cloud sessions. Each session gets its full instructions when it starts, and refuses to build when they arrive damaged.
  - To run pieces in Claude's cloud, this version of the kit must be installed in the cloud environment, by its setup script or in the repository's own `.claude/`; a session that finds an older one builds nothing and says so. Otherwise the pieces run on your machine.

  **Changing a position on evidence**

  - New bundle `hold-position`, off until you install it: `kanban-kit install hold-position --scope user`. It tells the agent to check a doubt of yours before it keeps or changes a choice, to follow a decision of yours, to argue with a reviewer's findings, and to say where a number came from. Not proven to change the agent's behaviour.
  - The `kk-advisor` skill marks each finding accepted, rejected or disputed, sends its rebuttal back to the advisor (at most two), and tells you where the two still disagree.

  **In the terminal UI,** the Bundles tab counts a skill once, however many files it has, and shows how many more files it holds.

  All of this except `hold-position` is in `lean-agents` 2.15.0.

## [0.37.1] - 2026-12-24

### Fixed

- **hook:** Wait for a slow git before letting a commit through ([#65](https://github.com/iamcaominhtien/kanban-agent-kit/pull/65))

  - Fixed: on a busy machine the `no-attribution` hook could give up on git after 0.8 seconds and let a commit under Claude's name through. It now gives all its questions 3.5 seconds together, inside the 5 seconds Claude Code allows.

## [0.37.0] - 2026-12-24

### Added

- **agents:** Run a story fully autonomously and let cloud children report back ([#64](https://github.com/iamcaominhtien/kanban-agent-kit/pull/64))

  - `lean-agents` 2.14.0: when you choose "Create and ship" for a story, `kk-breakdown` asks whether it should run fully autonomously. With yes, the planning session runs every piece itself in the background with `claude -p`, on its own machine or in its cloud session, answers and restarts the pieces, and comes back with one report. With no (the default) each piece stays a session you can open and step into. Yes does not widen what may be merged.
  - When a story runs in Claude's cloud sessions, each piece now messages the coordinating session as soon as it is done, blocked or failed. The coordinator still looks every 30 minutes, for a session that died or hangs.
  - Fixed: pieces run with `claude -p` in a terminal started from the main branch and missed what the story had already merged. They now start from the story branch.
  - `no-attribution` 1.1.0: the hook now also refuses a commit that git would record with Claude as author or committer, or sign with Claude's preset key, and gives the command that uses your identity. Before, it read only the text of the command, so commits made in a Claude cloud container carried Claude's name although the message was clean. Your own git config and signing are left alone. The check is in the `kanban-kit` binary: update it where you use the bundle, also in your cloud environment.
  - `kk-ship` checks the commit identity before its first commit, and gives a squash merge its own text, when the project wants no attribution: GitHub otherwise adds `Co-authored-by: Claude`.

## [0.36.0] - 2026-12-24

### Added

- **agents:** Let approved runs decide by themselves and end in one review ([#63](https://github.com/iamcaominhtien/kanban-agent-kit/pull/63))

  - `lean-agents` 2.13.0: after you approve a plan, `kk-ship` and `kk-breakdown` no longer stop to ask. A run decides what is cheap to undo by itself and lists every such choice under "For your review" in its final report.
  - Test rounds report every bug they can find at once, and there are at most three of them (a fourth only when a severe or blocking fault is left).
  - In a story, the session that started the pieces settles a blocked one, and pieces are merged into the story branch without waiting for you. Merging into the main branch still needs your permission.
  - Child sessions use the model and effort of the session that starts them, unless you name others.
  - `finish-rule` 1.2.0: Claude no longer asks about a choice that is cheap to undo; it takes the one it recommends and lists it in its report.


### Tests, build and CI

- Re-run jobs that found no runner ([#55](https://github.com/iamcaominhtien/kanban-agent-kit/pull/55))
- **auto:** Wait for the docs job manifest before checking it ([#61](https://github.com/iamcaominhtien/kanban-agent-kit/pull/61))

### Other

- Compact Claude Code sessions at 60% ([#56](https://github.com/iamcaominhtien/kanban-agent-kit/pull/56))

## [0.35.1] - 2026-12-23

### Fixed

- **kb:** Do not ask to listen again right after the user stopped a listener ([#60](https://github.com/iamcaominhtien/kanban-agent-kit/pull/60))

  After you stop a listening AI in the app, `kb` no longer tells it to listen again while it finishes the comments it already had.

## [0.35.0] - 2026-12-22

### Added

- **agents:** Ship without a board, with GitHub issues as tickets ([#54](https://github.com/iamcaominhtien/kanban-agent-kit/pull/54))

  - `lean-agents` 2.12.0: `kk-breakdown` and `kk-ship` now work without a Kanban board (for example in a Claude cloud session). Tickets become GitHub issues, after you approve, and test cases, runs and evidence are kept on the issue and pull request. A plan file is still available.
  - `kk-breakdown`: when the coordinating session is itself in the cloud, it now checks its cloud children about every 20 minutes instead of running a background loop, and tells you when one waits for your approval. Restarting the watcher on your machine no longer gives a piece more time.

## [0.34.1] - 2026-12-22

### Fixed

- **agents:** Keep findings open at the merge gate and start story sessions up front ([#51](https://github.com/iamcaominhtien/kanban-agent-kit/pull/51))

  - `kk-ship` no longer lets a reviewer's brief hide a finding, and merges only when every written case passes, with a few logged exceptions.
  - A `kk-breakdown` story run in the desktop app starts all its sessions at once, so it no longer waits for you to click between pieces.
  - `kk-breakdown` compares a design with what already ships before splitting the work.

## [0.34.0] - 2026-12-21

### Added

- **kb:** Attach evidence files to a test case ([#50](https://github.com/iamcaominhtien/kanban-agent-kit/pull/50))

  `kanban-kit kb test KEY TC-n run pass --attach shot.png --attach run.log` attaches evidence files to a test case, and `kb test KEY TC-n edit` takes `--attach`, `--data-file` and `--expected-file` (they add to the files the case has); `kb show KEY --only tests` lists them. Needs board 5.9.0 or later.

## [0.33.1] - 2026-12-21

### Fixed

- **agents:** Remove the platform footer from cloud descriptions ([#49](https://github.com/iamcaominhtien/kanban-agent-kit/pull/49))

  - **agents:** `kk-breakdown` now removes the "Generated by Claude Code" footer that the cloud platform appends to the pull request description of a story child run in Claude's cloud sessions, from your machine, once the child has reported. It never writes an empty description, and leaves any other text alone. Run `kanban-kit install lean-agents` again to get it.

## [0.33.0] - 2026-12-21

### Added

- **agents:** Ship stories on one branch, test from the user's side and merge by itself ([#48](https://github.com/iamcaominhtien/kanban-agent-kit/pull/48))

  - **agents:** `kk-breakdown` can ship a story by itself: the children's pull requests merge into one story branch and a final run opens one pull request to the main branch. You answer once, when you choose "Create and ship", whether the run may merge (children into the story branch; the story into the main branch, off by default) and whether it runs on this machine or in Claude's cloud sessions.
  - **agents:** `kk-ship` watches CI until it ends, fixes the red checks its change caused and merges only when its gates hold. Its test cases are now written from the user's side (a charter per piece), and `kk-tester-writer` and `kk-tester-execute` test as that user, with a new `blocker` severity.
  - Run `kanban-kit install lean-agents` again to get them.

## [0.32.0] - 2026-12-21

### Added

- **agents:** Add the kk-advisor skill and the no-attribution hook ([#47](https://github.com/iamcaominhtien/kanban-agent-kit/pull/47))

  - **agents:** new `kk-advisor` skill in `lean-agents`. Ask for an advisor, a review, a second opinion or a discussion and Claude works out what to hand over from the conversation, then starts the `kk-advisor` agent (Opus, medium effort). Run `kanban-kit install lean-agents` again to get it.
  - **hooks:** new `no-attribution` bundle (`kanban-kit install no-attribution --scope user`). A `git commit` or `gh pr` command that signs the commit or adds a `Co-Authored-By`, `Signed-off-by` or "Generated with Claude Code" line is refused before it runs, and Claude is told what to remove. Off by default; Claude Code only.

## [0.31.0] - 2026-12-21

### Added

- **kb:** Support kanban-board-mcp v5.8.0 canvas design system and stream anchors ([#45](https://github.com/iamcaominhtien/kanban-agent-kit/pull/45))

  - `kanban-kit kb canvas design-system ID [--section all|tokens|components|catalog]` and `kb canvas design-system-set ID (JSON | --file F | -)` for reading and updating Canvas Design Systems.
  - `kanban-kit kb canvas show ID [--frame F] [--path DIR [--force]]` to export frame files.
  - `kanban-kit kb stream wait` now displays `ds_rev` and Canvas comment anchor summaries (`point`, `element`, `box`, `freehand`).
  - Updated `kb doctor` tool baseline for `kanban-board-mcp` v5.8.0.

## [0.30.0] - 2026-12-21

### Added

- **kb:** Support kanban-board-mcp v5.7.1 comment streams and canvas/doc replies ([#44](https://github.com/iamcaominhtien/kanban-agent-kit/pull/44))

  - `kanban-kit kb stream`: subscribe, wait (default `--timeout 0` for indefinite long-poll), switch `batch`/`realtime` mode, flush, update subscriber state, and unsubscribe on Canvas and Docs live comment streams.
  - `kanban-kit kb canvases --all`: list canvases across all projects.
  - `kanban-kit kb canvas comment ... --as NAME` and `kanban-kit kb doc reply ... --as NAME`: pass the AI author name on comment replies.
  - Fix Antigravity `end-check` and `agy` headless runs (`-p=<prompt>`, dynamic `agy models` lookup, and `structured_output` parsing).


### Fixed

- **agents:** Keep kk-ship Phase 1 mandatory and move skip handoff to kk-breakdown ([#43](https://github.com/iamcaominhtien/kanban-agent-kit/pull/43))

## [0.29.0] - 2026-12-19

### Added

- Support Antigravity as a second agent

  - **Antigravity support (`--agent antigravity` or `KANBAN_KIT_AGENT=antigravity`)**: inspect start context (`list`, `status`, `context`, `memory`) and toggle Antigravity plugins, MCP servers, named hooks (`hooks.json`), `skills.json` skills, and standalone user skills (stashed safely to `~/.gemini/config/kanban-kit/disabled-skills/`).
  - **All 9 bundles on Antigravity**: `kanban-ticket`, `lean-agents`, `kk-setup`, `finish-rule`, `ownership`, `test-scope`, `limit-agents`, `end-check`, and `session-tick` install as native Antigravity plugins (`~/.gemini/config/plugins/` or `.agents/plugins/` with `--shared`), with native `<plugin>/hooks.json` handlers (`limit-agents` reconciles live running subagents from `conversation_summaries.db`; `end-check` evaluates the last reply via `agy -p --model flash_lite`).
  - **Antigravity usage & monitor (`usage`, `kanban-kit-app --agent antigravity`)**: read Antigravity transcripts under `~/.gemini/antigravity/brain/` for session history, token totals, loaded-vs-used tracking, Session v2 event logs, and the desktop monitor window.
  - **Antigravity setups, jobs, inbox & limits**: route personal notes to `~/.gemini/GEMINI.md` and `.agents/rules/kanban-kit-local.md`, store state and `limits.json` in `~/.gemini/config/kanban-kit/`, and run model jobs via `agy -p`.
  - **In-TUI agent switch (`a`)**: press `a` inside `kanban-kit tui` to switch between Claude Code (10 tabs) and Antigravity (9 tabs: `Plugins | MCP | Skills | Agents | Hooks | Limits | Bundles | Jobs | Inbox`).

## [0.28.0] - 2026-12-18

### Added

- **app:** Show a progress popup while the first read of a big folder runs ([#41](https://github.com/iamcaominhtien/kanban-agent-kit/pull/41))

  The window no longer freezes on the first start with a big history of sessions: it shows a progress popup while it reads the transcripts.

## [0.27.0] - 2026-12-18

### Added

- **app:** Session page v2, Agent page and event log ([#39](https://github.com/iamcaominhtien/kanban-agent-kit/pull/39))
- **app:** Show a progress popup while the first read of a big folder runs ([#41](https://github.com/iamcaominhtien/kanban-agent-kit/pull/41))

  The window no longer freezes on the first start with a big history of sessions: it shows a progress popup while it reads the transcripts.

## [0.25.1] - 2026-12-16

### Fixed

- **agents:** Close the gaps in kk-ship fast mode ([#36](https://github.com/iamcaominhtien/kanban-agent-kit/pull/36))

  Fixes gaps in the kk-ship fast mode: the final check now covers every case and edge check, your own scenarios become cases, and the switch back to the normal loop says which steps run again.

## [0.25.0] - 2026-12-16

### Added

- **agents:** Add a fast mode to kk-ship ([#34](https://github.com/iamcaominhtien/kanban-agent-kit/pull/34))

  The `kk-ship` skill in the `lean-agents` bundle has a fast mode: ask for it ("ship it fast") and it skips the case writer and the tester, keeps one advisor review and CI, and checks a list of edge cases (empty, very long, Unicode, unreadable folder). Reinstall with `kanban-kit install lean-agents --scope user` to get it.

## [0.24.0] - 2026-12-16

### Added

- Add the States and Palette screens ([#35](https://github.com/iamcaominhtien/kanban-agent-kit/pull/35))

  The app has a States screen and a command palette (Cmd+K, or `G` then a letter), and shows a card instead of a blank when sessions are missing, a log cannot be read, the start context is over its limit, or a cost is still being worked out.

## [0.23.0] - 2026-12-16

### Added

- Add the Insights and AiRun screens ([#33](https://github.com/iamcaominhtien/kanban-agent-kit/pull/33))

  The usage app has an Insights screen (automation, friction, ended cleanly, AI satisfaction and outcome, used vs loaded) and an AI analysis dialog that shows its cost before it runs. AI analysis stays off until you turn it on in Settings.

## [0.22.0] - 2026-12-16

### Added

- Add the Live screen ([#32](https://github.com/iamcaominhtien/kanban-agent-kit/pull/32))

  The app has a Live screen: it follows the running Claude Code session as it writes, with its agents and recent events.

## [0.21.0] - 2026-12-16

### Added

- Add the Context screen ([#31](https://github.com/iamcaominhtien/kanban-agent-kit/pull/31))

  The monitor app has a Start context screen: compare two stored runs, see which source grew, set the limit and save the current start context as a run.

## [0.20.0] - 2026-12-16

### Added

- Add the Settings screen ([#28](https://github.com/iamcaominhtien/kanban-agent-kit/pull/28))

  - New Settings screen in the usage app: set the start-context limit and warning level, hide or show sandbox sessions, group or list git worktrees, turn the AI analysis opt-in on or off, see the model price table and the index path, and reduce motion.

## [0.19.0] - 2026-12-15

### Added

- **agents:** Cut the time kk-ship spends after the build ([#29](https://github.com/iamcaominhtien/kanban-agent-kit/pull/29))

  `kk-ship` (lean-agents 2.8.0) is faster after the build: the draft pull request opens early so CI runs in parallel, the tester can reuse the builder's binary after a file-time check, whole-suite criteria are met by CI, and the tester makes one final run after the last change. Upgrade: `kanban-kit install lean-agents --scope user`.

## [0.18.0] - 2026-12-15

### Added

- Add the Loaded and Turnoff screens ([#26](https://github.com/iamcaominhtien/kanban-agent-kit/pull/26))

  The app has two more screens: Loaded vs used shows what Claude Code loads at the start of a session that was never called, with the tokens each costs, and lets you turn an item off after seeing the exact edit and the backup path.

## [0.17.0] - 2026-12-15

### Added

- Add the Projects screen ([#25](https://github.com/iamcaominhtien/kanban-agent-kit/pull/25))
- Add the Loaded and Turnoff screens ([#26](https://github.com/iamcaominhtien/kanban-agent-kit/pull/26))

  The app has two more screens: Loaded vs used shows what Claude Code loads at the start of a session that was never called, with the tokens each costs, and lets you turn an item off after seeing the exact edit and the backup path.


### Changed

- Name repeated words and share copied code ([#21](https://github.com/iamcaominhtien/kanban-agent-kit/pull/21))

## [0.16.0] - 2026-12-15

### Added

- Add the Usage and cost screen ([#24](https://github.com/iamcaominhtien/kanban-agent-kit/pull/24))

  The usage app has a Usage and cost screen: tokens and cost by day, model and agent, with the cache hit, cache read and write, compactions and effort.

## [0.15.0] - 2026-12-15

### Added

- Add the Overview screen ([#22](https://github.com/iamcaominhtien/kanban-agent-kit/pull/22))

  New: the Overview screen of `kanban-kit-app` (`--sample --screen Overview --shot DIR` draws it headless): this week's tokens and cost per day, the activity streak, cache hit, the agents of the latest session, the start context against its limit, and what is loaded but unused. A machine with no sessions shows the empty-project card.

## [0.14.0] - 2026-12-15

### Added

- Add the Sessions and Session screens ([#23](https://github.com/iamcaominhtien/kanban-agent-kit/pull/23))

  The usage app now has a Sessions screen (all sessions with status, model, tokens, cost, agents and lines changed, filterable and sortable) and a Session screen with the agent timeline.

## [0.13.0] - 2026-12-15

### Added

- Add the Kanban Kit usage app shell ([#20](https://github.com/iamcaominhtien/kanban-agent-kit/pull/20))

  New: a `kanban-kit-app` binary, the first part of the usage monitor window (the frame and its navigation; the screens come in the next releases). `kanban-kit app` starts it.


### Other

- **hooks:** Format and lint Rust after Claude Code edits ([#18](https://github.com/iamcaominhtien/kanban-agent-kit/pull/18))

## [0.12.0] - 2026-12-15

### Added

- Add the usage data layer and the usage CLI ([#19](https://github.com/iamcaominhtien/kanban-agent-kit/pull/19))

  New: `kanban-kit usage` shows the tokens and cost of your Claude Code sessions, per project, model, day and agent (`--json` for scripts), and which loaded items were never used. A project is the repository folder a session ran in, with its Claude worktrees folded in. `kanban-kit app` and the `A` key in the TUI are a launcher: the monitor window arrives with the next change, until then they say it is not found.

  The `--json` output carries, besides tokens and cost: `cost.source` (`cost-state`, `estimate`, `pending`, `unknown`, `no-usage`) with `cost.note`, `cost.price_table` and `cost.price_table_date` where they apply; per session `ended_cleanly`, `orphan`, `skipped_lines`, `date_suspect`, `started_at`, `has_unknown_model_cost` and `unpriced_models`; on `usage sessions` `unreadable_files`, `unreadable_paths`, `skipped_lines`, `warnings` (each with the file, the count and `first_line`) and `orphan_subagents`; on `usage report` `timezone`, `running_excluded` and, per group, `unpriced` (running sessions are left out of the totals); on `usage insights` `ended_cleanly_rate`, `ended_cleanly` and `finished_sessions`; per row of `usage loaded` `sessions_read` and `used_in_sessions`. Cache write splits that a Claude Code version did not record are `null`, never 0.

## [0.11.0] - 2026-12-14

### Added

- **kk-breakdown:** Ship each child of a story in its own session ([#17](https://github.com/iamcaominhtien/kanban-agent-kit/pull/17))

  - `kk-breakdown` (lean-agents 2.7.0) ships each child of a story in its own session, so the conversation that planned the story only coordinates and no longer fills up and compacts. In the desktop app each child gets a new session. In a terminal each child is a background `claude -p` run in its own worktree, in auto permission mode.

## [0.10.0] - 2026-12-14

### Added

- **kb:** Keep test-run proofs, check what the board kept, and test only what changed ([#16](https://github.com/iamcaominhtien/kanban-agent-kit/pull/16))

  - **`kb test KEY TC-n run`:**
    - `--file F` now gives the run's proof. Before, the file was dropped without a word.
    - After recording, the command prints what the board kept (`board has: TC-n tester pass, proof N chars`). If the board did not keep the run as sent, it exits 1 and says the run was already recorded.
    - It refuses (exit 2) flags it used to ignore, such as `--notes` and `--status`. Use `kb test KEY TC-n edit` for notes, status and the case text; `edit` records no run.
    - It refuses a blank proof, an empty or missing proof file, and extra words after `pass|fail`.
  - **`kb test KEY TC-n edit` and `rm`:** both refuse flags they would drop.
  - **Standard input:** `--notes -` and `--title -` now read it in every command. Before, they set the text to "-".
  - **`lean-agents` 2.6.0:**
    - The tester checks every clause of a case and writes one proof shape.
    - The builder records every self-test run and may not rewrite an expected result.
    - A case nobody can run is reported instead of being marked failed.
    - `kk-ship` and `kk-verify` run only the tests of what changed: none after a changelog or docs edit, and nothing again when nothing changed.
  - **`kanban-ticket` 2.2.0:** shows `--file F` for a run's proof.
  - **New option `test-scope`:** off by default, not proven to change behaviour. It is a rule file that keeps test runs to what changed and leaves the whole suite to CI, or to one run at the end. Turn it on with `kanban-kit install test-scope --scope user`.
  - **`finish-rule` 1.1.0:** an earlier green run counts as evidence when nothing it covers has changed since.
  - **Upgrade:** `kanban-kit install lean-agents --scope user`, the same for `kanban-ticket` and `finish-rule` (or the scope you installed them at).

## [0.9.0] - 2026-12-14

### Added

- Add the kk-breakdown skill to break a ready ticket into a story or sub-tasks and ship it ([#14](https://github.com/iamcaominhtien/kanban-agent-kit/pull/14))

  - New skill `kk-breakdown` in `lean-agents` 2.4.0: breaks a ticket that is ready into a story with child tickets or one task with sub-tasks, asks in detail when the ticket is not clear enough to split, writes each piece so a newcomer can build it (with diagrams, screenshots and data where they help), has an adviser review the plan, and ships it with `kk-ship` if you agree.
  - `kk-ship` now skips its planning phase when you picked "Create and ship" in `kk-breakdown`: the questions and the approval happen once, in `kk-breakdown`, and `kk-ship` goes straight to building. The choice is written in the ticket's work log, so a later session finds it.

- **kk-idea:** Agree a brief with the user first, then research against it and reply with the answer ([#15](https://github.com/iamcaominhtien/kanban-agent-kit/pull/15))

  - `lean-agents` 2.5.0: `kk-idea` first agrees a short brief with you (what the result is for, your quality bar, what you already ruled out) and waits for your answer before any research. The research follows that brief and does not reopen your constraints. The report and the last reply open with the answer you asked for; the list of searches and sources moves to an appendix. Upgrade with `kanban-kit install lean-agents --scope user` (or the scope you installed it at). A scripted run (`claude -p`) should say in its prompt to go on without asking.

## [0.8.0] - 2026-12-14

### Added

- **jobs:** Setups, jobs, an inbox and a learner with CLI and TUI, and a wiki in the CLI ([#12](https://github.com/iamcaominhtien/kanban-agent-kit/pull/12))

  New: `kanban-kit setups`, `jobs`, `inbox` and `wiki` commands and the Jobs and Inbox tabs of the TUI. Set up a job (convert changed documents on commit, or let the learner propose lessons from your Claude Code sessions), see what it costs, and approve what it writes one proposal at a time. `kanban-kit setups install daily-learn` installs the learner; `/kk-setup` helps you write other setups; the `session-tick` bundle tells you at session start how many proposals wait. `kanban-kit wiki` catalogs and searches your documents (diacritics do not matter) and distills short pages with a model. Nothing is written before you see it, and everything the kit adds can be removed again. See `docs/usage.md`.

## [0.7.0] - 2026-12-14

### Added

- **kk-ship:** One bounded loop with related tests only, PR and CI steps ([#13](https://github.com/iamcaominhtien/kanban-agent-kit/pull/13))

  - `lean-agents` 2.3.0: `kk-ship` runs one bounded loop. The user approves the plan only, test cases are written from it while the build runs, the advisor reviews before the testers, at most two tester rounds, only the tests related to a change are run, and the loop now includes the pull request and CI. The two tester agents reuse their own test driver and no longer guess names. Upgrade with `kanban-kit install lean-agents --scope user` (or the scope you installed it at).
  - `end-check` 1.1.0: a reply that ends while waiting for a background agent, task or CI run it started is no longer sent back. Upgrade with `kanban-kit install end-check --scope user`.

## [0.6.0] - 2026-12-13

### Added

- Add finish-rule, ownership and end-check, three opt-in options that help agents finish their work ([#11](https://github.com/iamcaominhtien/kanban-agent-kit/pull/11))

  - New options, all off by default: `finish-rule`, `ownership`, `end-check`. None is proven to change an agent's behaviour; in a small test `end-check` caught 3 of 9 unnecessary endings and let 4 of 4 normal ones through.
  - Bundles can now contain a hook of kind `prompt` (a small model checks the end of each reply). It needs no `kanban-kit` binary and is refused with `--shared`.
  - A bundle hook with a timeout outside 1 to 3600 seconds is refused.

## [0.5.0] - 2026-12-13

### Added

- Choose model and effort when spawning subagents, and require a final review in kk-ship ([#10](https://github.com/iamcaominhtien/kanban-agent-kit/pull/10))

  - The `lean-agents` bundle (2.2.0) tells an AI which model and effort to pick when it starts a subagent, and to ask you before naming a costlier model than its own.
  - `kk-advisor` now runs at effort `medium` by default instead of following the session's level.
  - `kk-ship` no longer lets a ticket move to review until the last re-check and review ran on the final change.
  - Upgrade with `kanban-kit install lean-agents`. A skill or agent file you edited by hand stops the upgrade (exit 3, nothing written); restore it or uninstall first.

## [0.4.0] - 2026-12-13

### Added

- Add the kk-idea skill to grow a rough idea into a researched, debated report ([#8](https://github.com/iamcaominhtien/kanban-agent-kit/pull/8))

  - New skill `kk-idea` in `lean-agents` (now 2.1.0): develops a rough idea into a researched, debated report. On sonnet, two runs of the current text cost 3.09 and 2.59 USD (about 5 and 7 minutes); an earlier, shorter draft cost 1.08 to 2.17 USD. The debate needs a model that starts subagents; haiku wrote it itself.
  - Research lanes return their queries and the source kinds that came back empty; if the prior-art lane only reworded one query, a second lane looks for an existing tool before the debate (seen once in a run). On request, `kk-advisor` gives a second opinion on the report.
  - A denied read or write now exits 1 (was 2) and tells you to check the permissions and run the command again.


### Fixed

- Name the Windows npm package kanban-kit-windows-x64, npm refused the win32 name as spam ([#7](https://github.com/iamcaominhtien/kanban-agent-kit/pull/7))

## [0.3.0] - 2026-12-13

### Added

- Publish to npm and Windows, and turn a user-scope MCP server off ([#5](https://github.com/iamcaominhtien/kanban-agent-kit/pull/5))

  - kanban-kit can be installed with npm: `npm i -g kanban-kit`, or tried with `npx kanban-kit tui`.
  - Releases include a Windows build (`x86_64-pc-windows-msvc`, a `.zip`).
  - An MCP server of `~/.claude.json` can be turned off for every project, from the TUI at user scope or with `kanban-kit disable mcp NAME --scope user`. A running Claude Code may write the server back: restart it after the change.
  - Installing a bundle with hooks through `npx` is refused with a message to install globally first.

## [0.2.0] - 2026-12-12

### Breaking changes

- Install context-saving skills and subagents, and work the Kanban board with kanban-kit kb ([#2](https://github.com/iamcaominhtien/kanban-agent-kit/pull/2))

  - BREAKING: `kanban-kit kanban skill` no longer turns the Kanban MCP server off. Add `--mcp-off` for the old behaviour; `kanban-kit kanban mcp` turns the server on only when kanban-kit turned it off. The `kanban-ticket` skill no longer uses Python or the REST API: it calls `kanban-kit kb`, which needs `kanban-kit` on PATH and a board app running (board 5.6.0).
  - New: `kanban-kit kb` (tickets, items, docs, drawings, schedules, knowledge, `batch`, `call`, `doctor`).
  - New: `kanban-kit install`, `uninstall` and `bundles` for skills, subagents and hooks, with safe writes and a manifest; bundles `kanban-ticket`, `lean-agents`, `limit-agents`; commands `agent`, `subagent-model`, `limits`, `memory`; TUI tab "Limits" and keys `m`, `d`, `F`; `K` has three states.
  - Fixed: the TUI no longer spins at 100% CPU after its terminal is closed; a settings file with a duplicate key written with escapes is refused instead of losing one of the blocks.
  - Measured: with haiku on five small tasks the skill and the MCP tools finished 10/10 each; the skill used about 28% fewer input tokens per run (143,000 against 199,000, mostly cache reads) at the same reported cost. The three agents and the skill add about 270 tokens to the first request.

## [0.1.0] - 2026-12-12

### Added

- Add kanban-kit to switch Claude Code plugins, MCP, skills, agents and tools ([#1](https://github.com/iamcaominhtien/kanban-agent-kit/pull/1))

  `kanban-kit` shows what Claude Code loads at the start of a session (system prompt, tool schemas, MCP instructions, skill and agent listings), measured from the first request recorded in your own transcripts, and switches plugins, MCP servers, claude.ai connectors, skills, agents, desktop-app tools and built-in tools on or off, at user or project scope, from a CLI (`list`, `status`, `enable`, `disable`, `context`) or a six-tab TUI. Every change is a minimal edit of the settings file with a backup and a diff to confirm. Switching off the built-in `Artifact` and `Workflow` tools cut a real first request from 44.8k to 30.3k tokens.
