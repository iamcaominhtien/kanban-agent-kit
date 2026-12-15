# Contributing

```bash
cargo build                  # target/debug/kanban-kit
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --locked -- -D missing_docs -D clippy::missing_docs_in_private_items   # a doc on every item
cargo test --workspace --locked
python3 -m unittest discover -s tools -p 'test_*.py'    # the release tool
```

Tests run in a sandbox HOME and never touch the real `~/.claude*`.
CI (`.github/workflows/ci.yml`) runs the same on Linux, macOS and Windows for every pull request and on `main`.

## Claude Code hooks

If you use Claude Code in this repository, `.claude/settings.json` adds two hooks for Rust:
`rustfmt` on every edited `.rs` file, and one `cargo clippy` check when a reply that edited Rust
ends, whose lints go back to Claude to fix. They need `python3`, `cargo` and `rustfmt` (the release
tool needs `python3` already). Switch them off with `KANBAN_KIT_RUST_HOOKS=0`, exported before you
start `claude` or set under `"env"` in `.claude/settings.local.json`. They are a convenience: CI
still runs the full checks above.

## Pull requests

Pull requests are **squash-merged**: the title becomes the one commit on `main`, and the
release is made from it. So the title is a [Conventional Commits](https://www.conventionalcommits.org/)
subject, in English, imperative, without a final period (CI checks it):

```
kind(scope): subject
kind(scope)!: subject     <- a breaking change
```

| Kind | For | Next version |
| --- | --- | --- |
| `feat` | a new feature, or a feature that does more | minor: 0.3.1 → 0.4.0 |
| `fix` | a bug fix, a hotfix included | patch: 0.3.1 → 0.3.2 |
| `perf` | faster or lighter, same behaviour | patch |
| `feat!`, `fix!`, or `BREAKING CHANGE:` in the description | a change that breaks what users rely on: a command or flag, the `--json` shape, how a setting is written | major: 1.4.2 → 2.0.0 (minor while the version is 0.x) |
| `docs`, `test`, `ci`, `build`, `refactor`, `style`, `chore` | everything else | no release of its own; listed in the next release |

A big feature is still `feat`: the size of a change does not set the version, what it does
to users does. A PR of the last row is not released on its own: the next PR that releases
lists it in its notes.

Scopes are optional; the usual ones: `core`, `cli`, `tui`, `context`, `config`, `docs`, `ci`.

The description follows `.github/pull_request_template.md`. Its **Release notes** section is
copied under the PR's title into `CHANGELOG.md` and the GitHub release: write it for users
(what they can now do, what they must change), or "None" when the title says it all. The
Summary and Testing sections are for the reviewer and are not copied.

In the repository settings, squash merging should use **the pull request title** as the
commit message, so that what CI checked is what lands on `main`.

## Releases

The merged commit of a pull request **is** the release, so a pull request that releases
(`feat`, `fix`, `perf`, or breaking) carries its new version itself:

1. Open the PR, then run, on its branch:

   ```bash
   python3 tools/release.py bump --pr <number>
   ```

   It reads the PR's title and description with `gh`, works out the version from the last
   `vX.Y.Z` tag and the title (the table above), writes it into `Cargo.toml` (the workspace
   version the crates inherit) and the workspace entries of `Cargo.lock`, and writes the
   section of `CHANGELOG.md`: the PR under its title, with its **Release notes**, and the PRs
   merged since the last release that did not bump the version. Commit it
   (`chore(release): vX.Y.Z`) and push. Without `gh`: `--title "feat: …" --notes-file notes.md`.
2. Run it again after changing the title or the release notes: it rewrites the same section.
3. CI (`.github/workflows/pr.yml`) fails while the version is not the one the title asks for,
   the version files disagree, or `CHANGELOG.md` has no section for it.
4. When the PR is merged, `.github/workflows/release.yml` builds `kanban-kit` for
   `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`, `x86_64-apple-darwin` and
   `x86_64-pc-windows-msvc`, checks that
   each binary reports the release's version, and publishes the GitHub release `vX.Y.Z`
   (tagged on the merged commit) with that `CHANGELOG.md` section as notes and one
   `kanban-kit-vX.Y.Z-<target>.tar.gz` (`.zip` for Windows) plus its `.sha256` per target. The release stays a
   draft until every build is attached, so a failed build leaves no tag. Nothing more is
   committed to `main`.
5. When that workflow has finished, `.github/workflows/npm.yml` puts the release's binaries on
   npm (`tools/npm_pack.py`): `kanban-kit-darwin-arm64`, `-darwin-x64`, `-linux-x64`,
   `-windows-x64`, then `kanban-kit`, which runs the one that fits. It needs the repository
   secret `NPM_TOKEN` (an npm automation token) and says so, without failing, when it is
   missing. Run it by hand (Actions, npm, Run workflow) to publish a release again: a package
   already on npm is skipped. The Windows package needs the Windows archive, so a release
   made before the Windows build existed cannot be published this way.

Before the first tag exists, the version already in `Cargo.toml` is the first release and
`bump` only writes its `CHANGELOG.md` section. After it, two PRs that both release cannot both
keep the same version: once one is merged, the other has a conflict in the version files;
update it from `main` and run `bump` again.

A version above the one the title asks for (a jump to 1.0.0) is accepted: set it by hand,
with its `CHANGELOG.md` section.

`python3 tools/release.py version` prints the version, `notes VERSION` prints a release's notes.
