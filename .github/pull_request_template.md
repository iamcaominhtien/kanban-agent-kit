<!--
Title: a Conventional Commits subject, which becomes the squash commit and sets the version:
  feat(scope): …   new feature                 -> minor (0.1.0 -> 0.2.0)
  fix(scope): …    bug fix (hotfix too)        -> patch (0.1.0 -> 0.1.1)
  perf: …          faster, same behaviour      -> patch
  feat!: … / fix!: …  breaking change          -> major (minor while 0.x)
  docs: / test: / ci: / build: / refactor: / chore:  -> no release of its own
For feat, fix and perf, run `python3 tools/release.py bump --pr <number>` once the PR
exists (again after editing the title or the release notes) and push the result.
-->

## Summary

<!-- What changes and why, for the reviewer. -->

## Release notes

<!-- What users of kanban-kit should know. `release.py bump` copies it under the PR's title
into CHANGELOG.md, which is the release's notes. Write "None" when the title says it all. -->

## Testing

<!-- Commands run, and what you looked at in the TUI. -->
