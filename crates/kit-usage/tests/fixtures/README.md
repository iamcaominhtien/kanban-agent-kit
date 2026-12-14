# Fixtures

`home/.claude/projects` holds sanitised copies of real Claude Code transcripts, one per shape
(`tools/build_fixture_home.py`, `tools/make_fixtures.py`). Text, tool input and output, titles, prompts, paths and ids are
replaced or dropped by a whitelist; numbers, models, tool names, times and versions are real.
`expected.json` is computed by the independent `tools/usage_oracle.py` on the original file (and checked equal on the copy).

| Shape | What it is |
| --- | --- |
| plain, multicost, subagents, nocost, fork, compact, sandbox | real files, sanitised |
| oldver | synthetic: a real file with `effort`, cost-state lines, the cache split removed and version 2.0.10 |
| running | synthetic: the first 60 % of a real file, no cost-state, last line cut in half |

`shapes/.claude/projects` holds small synthetic files, one per shape the real transcripts show only
sometimes (no real text, paths or ids; written by hand for `tests/shapes.rs`, which checks each one):

| Shape | Folder | What it is |
| --- | --- | --- |
| F-trunc | `-shape-trunc` | the last line is half written (no newline): it waits for the next read |
| F-worktree | `-shape-worktree*` | one repository and two Claude worktrees of it (`/.claude/worktrees/w1`, `w2`) |
| F-badline | `-shape-badline` | byte order mark, a line that is not JSON, a NUL line, CRLF line ends, blank lines |
| F-hook | `-shape-hook` | a `stop_hook_summary` with one failed hook |
| F-deleted | `-shape-deleted` | a normal transcript; the test removes a copy of it to see the row kept as `deleted` |
| F-empty | `-shape-empty` | a zero-byte file and a file with only `custom-title` and `file-history-snapshot` lines |
| F-unicode | `-shape-unicode` | a `cwd` with accents and Japanese, a 160 character tool name |
| F-orphan-sub | `-shape-orphan` | a subagent folder whose main transcript is not there |
