# 08. Installing bundles: design and decisions (M2)

Written 2026-12-12 after the design spike (Opus, read-only), the build, 50 tester cases (KAK-6, TC-1..TC-50), the tester's independent re-check and an Opus review of the diff. Code: `crates/kit-core/src/install.rs`, `bundles.rs`, `plan.rs`; CLI in `crates/kit-cli/src/cli.rs`; tests in `crates/kit-cli/tests/install.rs` and `crates/kit-core/tests/install.rs`.

## What it does

A **bundle** is a named, versioned set of skill folders, agent definitions and hook entries. `kanban-kit install <bundle>` puts them where Claude Code reads them and records every file and hook in the ownership manifest; `uninstall` takes back only what is still exactly as installed.

| Piece | Where it goes |
|---|---|
| Skill files (`<name>/SKILL.md`, scripts) | `~/.claude/skills/` (user) or `<repo>/.claude/skills/` (`--scope project --shared`) |
| Agent file (`<name>.md`) | `~/.claude/agents/` or `<repo>/.claude/agents/` (same flags) |
| Hook entry | the settings file of the scope: `~/.claude/settings.json`, or `<main checkout>/.claude/settings.local.json` (project) |

Hooks are refused with `--shared`: the command holds a path on the user's machine and would be committed. Files are refused at project scope without `--shared`: there is no git-ignored skills folder.

**Hook kinds (KAK-9).** A hook in `bundle.json` has `kind`: `command` (the default; `args` run after the kit's binary) or `prompt` (`prompt` is text Claude Code gives to a small model, `model` optional, `args` not allowed). A prompt hook writes `{"type":"prompt","prompt":...,"model":...,"timeout":...}`, needs no kit binary (so `install` works with no `kanban-kit` on PATH), and holds no path, but `--shared` still refuses it: lifting that is a separate decision. The handler JSON of `command` hooks is unchanged byte for byte. Removal, upgrade and adopt compare handler JSON, so they work for both kinds.

## Rules that keep the user's data safe

1. The kit adds its **own matcher group** to `hooks.<Event>` and never edits or reorders a group or handler the user wrote. Uninstall removes one handler that is exactly equal to the recorded one, from the group that has the kit's shape (same matcher, one handler) when several hold it; a group is removed only if that left it empty.
2. Only the levels the kit created are pruned (`hooks`, `hooks.<Event>`): the manifest keeps `hooks_existed` and `event_existed` per hook, and when the creator of a container is uninstalled first, the flag moves to the next bundle that still uses it. A user's empty `"Stop": []` stays.
3. A path that exists but is not recorded is a **conflict** (exit 3). `--adopt` takes over a file or a hook that is byte-identical to the bundle's (how an interrupted install is repaired). An identical hook already in the settings but not recorded is also a conflict.
4. Content hashes (sha256) in the manifest decide "did the user change it". An edited file is kept on uninstall and reported (`kept`); an edited hook entry likewise; an upgrade over an edited file or hook is refused (exit 3) and lists them. A file that already holds the new version's bytes is an interrupted upgrade, not an edit.
5. An upgrade onto a path the user already has (a file the new version adds) is a conflict like a first install. A downgrade is refused. A hook whose slot (file, event, matcher) gets a new handler is replaced where it stands.
6. Writes: plain files first, then settings files, the manifest last. New files are linked into place (`hard_link`, fails if the path appeared), so another program's file is never replaced. Every overwrite and removal is backed up first (including the manifest). If a write fails part-way, what the commit already wrote is undone (only files that still hold exactly what we wrote); if that cannot be done, the error lists what stayed, and the commit is not retried.
7. Two kanban-kit processes take turns: an exclusive lock on the HOME folder is held while planning and writing (no lock file is left behind).
8. Symlinked skills/agents parents are followed; a symlinked bundle folder or file is refused. Settings files that are symlinks are followed as before (writes go to the real file).
9. A file with a duplicate key (also one spelled with escapes) is refused (exit 2) instead of being edited, and a UTF-8 byte order mark and CRLF line endings are kept.

## Decisions the tester's cases disagreed with

Seven cases failed against the first build. After an advisor review the outcome is below.

| Case | The case expects | Outcome |
|---|---|---|
| TC-5 | after uninstall, a settings file the kit created is gone | **code changed**: the record keeps `file_existed`; uninstall removes the file (with a backup) only when it is still an empty object, so anything the user or another tool wrote keeps it |
| TC-30 | a symlinked settings file is refused | **case changed**: followed (dotfile managers; enable/disable always did this). A *dangling* link is now a clear exit 2 instead of a raw I/O error |
| TC-37 | a non-repo subdirectory is refused for project scope | **case changed**: allowed, as Claude Code treats the folder as the project; git's stderr is no longer shown |
| TC-38 | a worktree whose main checkout was deleted is refused | **code changed**: exit 2 with `git worktree repair` / `prune` advice, nothing written |
| TC-40 | a duplicate key is edited byte-for-byte | **case changed** for plain duplicates (refused, no safe edit exists). **Code changed**: keys are compared decoded, so `"hooks"` and `"hook\u0073"` are duplicates too (before, the first block was silently dropped), and `--reformat` never rewrites a file with duplicate keys |
| TC-46 | an unknown CamelCase hook event is refused | **case changed**: accepted; a hard-coded list would go stale |
| TC-50 | the same bundle installed at user and project scope at once | **both**: refused (exit 3) only when a hook is involved (it would run twice); a bundle of skills or agents installs at both scopes |

## Not built (on purpose)

`--force`; editing inside a user's group; hooks at `--shared`; bundles fetched from outside the binary (a folder named by `KANBAN_KIT_BUNDLE_DIR` is read for development and tests); handler types other than `command`; plugin packaging; Codex/Antigravity output; TUI screens (CLI only).

## Numbers

- 200,000 keys (15 MB settings file): adding a hook took 8 min 05 s before a quadratic key lookup in `patch.rs` was fixed, 3.0 s after (regression test: 43 s and failing without the fix, 0.56 s with).
- Backups per file: the newest 20 are kept (existing rule).
