"""Versions and release notes of kanban-kit, set in each pull request: the merged
commit of a pull request is the release (CONTRIBUTING.md has the rules).

The version follows from the title of the pull request (Conventional Commits,
kept by squash merging), against the last release tag:

- a breaking change (`feat!:`, `fix!:`, or "BREAKING CHANGE" in the
  description) bumps the major version, the minor one while the major is 0;
- `feat:` bumps the minor version;
- `fix:` and `perf:` bump the patch version;
- anything else (`docs:`, `test:`, `ci:`, `chore:`, `refactor:`, ...) keeps the
  version, and is listed in the notes of the next release.

A version set by hand above that (a jump to 1.0.0) is accepted.

    python3 tools/release.py bump --pr 12           # in a PR: write the version and the CHANGELOG.md section
    python3 tools/release.py bump --title "feat: x" [--notes-file F]   # the same without GitHub
    python3 tools/release.py check --title T --body-file F   # CI: the PR holds the version its title asks for
    python3 tools/release.py notes VERSION          # the CHANGELOG.md section of VERSION (the release's notes)
    python3 tools/release.py version                # the version in Cargo.toml

`bump` writes the version into the package files, and a section for it at the top
of CHANGELOG.md: this pull request under its kind, with the "## Release notes"
section of its description under it, and the pull requests merged since the last
release that did not bump the version. `--pr` reads the title and the description
with `gh`, GitHub's CLI.
"""

import argparse
import datetime
import json
import re
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
#: The repository, for the links to pull requests.
REPO = "iamcaominhtien/kanban-agent-kit"
#: The branch releases are made from.
MAIN = "origin/main"
#: Files that hold the version, with the pattern of the line that holds it.
#: `Cargo.toml` has one `version = "..."` at the start of a line: `[workspace.package]`,
#: which both crates inherit. `Cargo.lock` repeats it for the workspace crates
#: (see `set_lock_version`), so it is checked and rewritten with them.
VERSION_FILES = {
    "Cargo.toml": r'(?m)^(version = ")([^"]+)(")',
}
#: The workspace crates whose entries in Cargo.lock carry the version.
LOCK_CRATES = ("kit-core", "kit-cli", "kit-usage", "kit-app")
CHANGELOG = "CHANGELOG.md"
CHANGELOG_HEADER = """# Changelog

Every release of kanban-kit, newest first. The versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html); the notes come from the
pull requests (see CONTRIBUTING.md).
"""
#: A Conventional Commits title: `kind(scope)!: subject`.
TITLE = re.compile(r"^(?P<kind>[a-z]+)(?:\((?P<scope>[^)]*)\))?(?P<bang>!)?:\s*(?P<subject>.+)$")
#: The number of the pull request a squash commit came from: `subject (#12)`.
PR_NUMBER = re.compile(r"\s*\(#(\d+)\)\s*$")
#: The section of a pull request description that goes into the notes.
NOTES_HEADING = re.compile(r"(?im)^#{1,3}\s*release notes?\s*$")
#: A version section of CHANGELOG.md: `## [1.2.3] - 2026-11-22`.
SECTION = re.compile(r"(?m)^## \[(?P<version>[^\]]+)\][^\n]*\n")
#: Groups of the notes, in their order, by kind of change.
GROUPS = [
    ("Breaking changes", None),
    ("Added", {"feat"}),
    ("Fixed", {"fix"}),
    ("Performance", {"perf"}),
    ("Changed", {"refactor", "style"}),
    ("Documentation", {"docs"}),
    ("Tests, build and CI", {"test", "build", "ci"}),
]
#: Kinds that bump the version, and how.
BUMPS = {"feat": "minor", "fix": "patch", "perf": "patch"}
#: Notes sections that mean "nothing to say".
EMPTY_NOTES = {"", "none", "n/a", "-", "no", "nothing"}


@dataclass
class Change:
    """One pull request (or a commit pushed to main without one)."""

    title: str
    #: The Conventional Commits kind (`feat`, `fix`, ...), or "other".
    kind: str = "other"
    scope: str = ""
    breaking: bool = False
    #: The subject of the title, without its kind and scope.
    subject: str = ""
    #: The pull request's number, or None when it is not known.
    number: int | None = None
    #: The "Release notes" section of its description, or "".
    notes: str = ""


def parse(title: str, body: str = "", number: int | None = None) -> Change:
    """The change a pull request title (and description) describes; a title
    that ends with `(#N)`, as a squash commit does, gives the number."""
    m = PR_NUMBER.search(title)
    if m and number is None:
        number = int(m.group(1))
    title = PR_NUMBER.sub("", title).strip()
    m = TITLE.match(title)
    if not m:
        return Change(title=title, subject=title, number=number, notes=release_notes(body))
    breaking = bool(m.group("bang")) or "BREAKING CHANGE" in body or "BREAKING-CHANGE" in body
    return Change(
        title=title,
        kind=m.group("kind"),
        scope=m.group("scope") or "",
        breaking=breaking,
        subject=m.group("subject").strip(),
        number=number,
        notes=release_notes(body),
    )


def release_notes(body: str) -> str:
    """The text of the "## Release notes" section of a pull request
    description, without HTML comments; "" when there is none or it says none."""
    body = re.sub(r"<!--.*?-->", "", body or "", flags=re.S)
    m = NOTES_HEADING.search(body)
    if not m:
        return ""
    rest = body[m.end() :]
    end = re.search(r"(?m)^#{1,3}\s|^---\s*$", rest)
    text = (rest[: end.start()] if end else rest).strip()
    return "" if text.lower().strip(".") in EMPTY_NOTES else text


def parse_version(version: str) -> tuple[int, int, int]:
    """`"1.2.3"` as `(1, 2, 3)`."""
    major, minor, patch = (int(x) for x in version.split("."))
    return major, minor, patch


def level(change: Change) -> str | None:
    """The part of the version a change bumps: "major", "minor", "patch",
    or None when it keeps the version."""
    if change.breaking:
        return "major"
    return BUMPS.get(change.kind)


def bump(version: str, part: str) -> str:
    """`version` bumped by `part`; a breaking change bumps the minor version
    while the major version is 0."""
    major, minor, patch = parse_version(version)
    if part == "major" and major == 0:
        part = "minor"
    if part == "major":
        return f"{major + 1}.0.0"
    if part == "minor":
        return f"{major}.{minor + 1}.0"
    return f"{major}.{minor}.{patch + 1}"


def expected_version(released: str, change: Change) -> str:
    """The version a pull request must carry: the last release `released`,
    bumped as its title says (kept when it bumps nothing)."""
    part = level(change)
    return bump(released, part) if part else released


def verdict(released: str, current: str, change: Change) -> str | None:
    """What is wrong with the version `current` of a pull request, or None.
    A version above the expected one is accepted only for a release (a
    version set by hand, as 1.0.0)."""
    want = expected_version(released, change)
    if current == want:
        return None
    if level(change) and parse_version(current) > parse_version(want):
        return None
    if level(change) is None:
        return f"the title “{change.title}” releases nothing, so the version stays {released} (it is {current})"
    return f"the title “{change.title}” makes this release {want} (the version is {current})"


def _item(change: Change, repo: str) -> str:
    """One change as a line of the notes, with its description's notes under it."""
    scope = f"**{change.scope}:** " if change.scope else ""
    subject = change.subject[:1].upper() + change.subject[1:]
    link = f" ([#{change.number}](https://github.com/{repo}/pull/{change.number}))" if change.number and repo else ""
    line = f"- {scope}{subject}{link}"
    if change.notes:
        line += "\n\n" + "\n".join(("  " + x if x.strip() else "") for x in change.notes.splitlines()) + "\n"
    return line


def notes(changes: list[Change], repo: str) -> str:
    """The release notes: the changes grouped by kind, breaking ones first."""
    out = []
    for name, kinds in GROUPS:
        members = [c for c in changes if c.breaking] if kinds is None else [c for c in changes if c.kind in kinds and not c.breaking]
        if members:
            out.append(f"### {name}\n\n" + "\n".join(_item(c, repo) for c in members))
    others = [c for c in changes if not c.breaking and not any(kinds and c.kind in kinds for _, kinds in GROUPS)]
    if others:
        out.append("### Other\n\n" + "\n".join(_item(c, repo) for c in others))
    return "\n\n".join(out) + "\n" if out else "No user-facing change.\n"


def changelog(existing: str, version: str, date: str, body: str, released: str | None = None) -> str:
    """CHANGELOG.md with the section of `version` at the top, in place of a
    section not released yet (`version` itself, or any above `released`)
    that an earlier bump of the same pull request wrote."""
    rest = existing[len(CHANGELOG_HEADER) :] if existing.startswith(CHANGELOG_HEADER) else existing
    rest = rest.lstrip("\n")
    first = SECTION.match(rest)
    stale = first and (
        first.group("version") == version or (released is not None and parse_version(first.group("version")) > parse_version(released))
    )
    if stale:
        following = SECTION.search(rest, first.end())
        rest = rest[following.start() :] if following else ""
    section = f"## [{version}] - {date}\n\n{body.strip()}\n"
    return CHANGELOG_HEADER + "\n" + section + ("\n" + rest if rest.strip() else "")


def section(text: str, version: str) -> str | None:
    """The body of the CHANGELOG.md section of `version`, or None."""
    for m in SECTION.finditer(text):
        if m.group("version") == version:
            following = SECTION.search(text, m.end())
            return text[m.end() : following.start() if following else len(text)].strip() + "\n"
    return None


def set_version(root: Path, version: str) -> None:
    """Writes `version` into every file of VERSION_FILES."""
    for name, pattern in VERSION_FILES.items():
        path = root / name
        text = path.read_text(encoding="utf-8")
        new, count = re.subn(pattern, lambda m: m.group(1) + version + m.group(3), text, count=1)
        if count != 1:
            raise SystemExit(f"no version line in {name}")
        path.write_text(new, encoding="utf-8")
    set_lock_version(root, version)


def lock_pattern(crate: str) -> str:
    """The `version = "..."` line of a workspace crate in Cargo.lock."""
    return rf'(?m)^(name = "{re.escape(crate)}"\nversion = ")([^"]+)(")'


def set_lock_version(root: Path, version: str) -> None:
    """Writes `version` into the entries of the workspace crates in Cargo.lock,
    as `cargo` would, without needing it (a lock without them is left alone)."""
    path = root / "Cargo.lock"
    if not path.exists():
        return
    text = path.read_text(encoding="utf-8")
    for crate in LOCK_CRATES:
        text = re.sub(lock_pattern(crate), lambda m: m.group(1) + version + m.group(3), text, count=1)
    path.write_text(text, encoding="utf-8")


def versions(root: Path) -> dict[str, str]:
    """The version written in each file of VERSION_FILES, and in Cargo.lock."""
    out = {}
    for name, pattern in VERSION_FILES.items():
        m = re.search(pattern, (root / name).read_text(encoding="utf-8"))
        out[name] = m.group(2) if m else ""
    lock = root / "Cargo.lock"
    if lock.exists():
        text = lock.read_text(encoding="utf-8")
        for crate in LOCK_CRATES:
            m = re.search(lock_pattern(crate), text)
            out[f"Cargo.lock ({crate})"] = m.group(2) if m else ""
    return out


def current_version(root: Path) -> str:
    """The version in Cargo.toml."""
    return versions(root)["Cargo.toml"]


def _git(*args: str) -> str:
    """The output of a git command run at the root of the repository."""
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout


def last_release(ref: str = MAIN) -> str | None:
    """The version of the last release reachable from `ref` (its `vX.Y.Z`
    tag), or None before the first one."""
    tags = [t for t in _git("tag", "--merged", ref, "--list", "v*").split() if re.fullmatch(r"v\d+\.\d+\.\d+", t)]
    return max((t[1:] for t in tags), key=parse_version, default=None)


def unreleased(released: str | None, ref: str = MAIN) -> list[Change]:
    """The pull requests merged into `ref` since the last release (they kept
    the version), oldest first, from the subjects of their squash commits."""
    span = f"v{released}..{ref}" if released else ref
    subjects = _git("log", "--first-parent", "--reverse", "--format=%s", span).splitlines()
    return [parse(s) for s in subjects if s.strip() and not s.startswith("chore(release):")]


def pull_request(number: int) -> tuple[str, str]:
    """A pull request's title and description, read with `gh`."""
    result = subprocess.run(
        ["gh", "pr", "view", str(number), "--json", "title,body"], cwd=ROOT, capture_output=True, text=True, check=False
    )
    if result.returncode != 0:
        raise SystemExit(f"gh cannot read PR #{number}: {result.stderr.strip()} (give --title and --notes-file instead)")
    data = json.loads(result.stdout)
    return data["title"], data.get("body") or ""


def cmd_bump(args: argparse.Namespace) -> int:
    """Writes the version a pull request's title asks for, and its notes."""
    title, body = (args.title, "") if args.title else pull_request(args.pr)
    if args.notes_file:
        body = "## Release notes\n\n" + Path(args.notes_file).read_text(encoding="utf-8")
    change = parse(title, body, args.pr)
    released = last_release()
    path = ROOT / CHANGELOG
    existing = path.read_text(encoding="utf-8") if path.exists() else ""
    today = datetime.date.today().isoformat()
    if released is None:
        # The first release: the version already in Cargo.toml is the one to release.
        version = current_version(ROOT)
        path.write_text(changelog(existing, version, today, notes([change], REPO)), encoding="utf-8")
        print(f"first release {version}: notes in {CHANGELOG}")
        return 0
    version = expected_version(released, change)
    if version == released:
        print(f"“{change.title}” releases nothing: the version stays {released}")
        return 0
    set_version(ROOT, version)
    body = notes([*unreleased(released), change], REPO)
    path.write_text(changelog(existing, version, today, body, released), encoding="utf-8")
    print(f"version {version} ({level(change)} after {released}), notes in {CHANGELOG}, Cargo.toml and Cargo.lock updated")
    return 0


def cmd_check(args: argparse.Namespace) -> int:
    """Fails when the pull request does not hold the version its title asks
    for, or when the files disagree."""
    body = Path(args.body_file).read_text(encoding="utf-8") if args.body_file else ""
    change = parse(args.title, body)
    found = versions(ROOT)
    problems = []
    if len(set(found.values())) != 1:
        problems.append("the version files disagree: " + ", ".join(f"{k} {v}" for k, v in found.items()))
    current = found["Cargo.toml"]
    released = last_release()
    if released is None:
        # Before the first release the version is whatever Cargo.toml says, with its notes.
        if section((ROOT / CHANGELOG).read_text(encoding="utf-8"), current) is None:
            problems.append(f"{CHANGELOG} has no section for {current}, the first release")
    else:
        problem = verdict(released, current, change)
        if problem:
            problems.append(problem)
        if current != released and section((ROOT / CHANGELOG).read_text(encoding="utf-8"), current) is None:
            problems.append(f"{CHANGELOG} has no section for {current}")
    if problems:
        for p in problems:
            print(f"::error::{p}")
        print("Run: python3 tools/release.py bump --pr <number>, then commit and push.")
        return 1
    print(f"version {current}: ok (last release {released})")
    return 0


def main() -> int:
    """Runs one of the commands of the module's docstring."""
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("bump", help="write the version a PR's title asks for, and its section of CHANGELOG.md")
    p.add_argument("--pr", type=int, help="the pull request's number (its title and description are read with gh)")
    p.add_argument("--title", help="the PR title, instead of reading it with gh")
    p.add_argument("--notes-file", help="the release notes, instead of the PR's 'Release notes' section")
    p = sub.add_parser("check", help="fail unless the version is the one the PR title asks for")
    p.add_argument("--title", required=True)
    p.add_argument("--body-file", help="the PR description")
    p = sub.add_parser("notes", help="print the CHANGELOG.md section of a version")
    p.add_argument("version")
    sub.add_parser("version", help="print the version in Cargo.toml")
    args = parser.parse_args()
    if args.command == "bump":
        if not args.pr and not args.title:
            parser.error("bump needs --pr or --title")
        return cmd_bump(args)
    if args.command == "check":
        return cmd_check(args)
    if args.command == "notes":
        text = section((ROOT / CHANGELOG).read_text(encoding="utf-8"), args.version)
        if text is None:
            raise SystemExit(f"no section for {args.version} in {CHANGELOG}")
        print(text, end="")
        return 0
    print(current_version(ROOT))
    return 0


if __name__ == "__main__":
    sys.exit(main())
