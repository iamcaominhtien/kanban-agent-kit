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
