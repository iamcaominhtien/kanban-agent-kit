"""Which platforms a GitHub release holds, and the line of its notes that names the
ones it does not hold yet (release.yml).

    python3 tools/release_assets.py notes VERSION NOTES_FILE [ASSET...]

prints NOTES_FILE with that line brought up to date for the attached ASSETs, and
fails when no platform is complete: such a release is not published.
"""

from __future__ import annotations

import sys
from pathlib import Path

import npm_pack

#: Starts the part of the notes this tool owns; everything after it is rewritten.
MARK = "<!-- platforms-missing -->"


def missing(version: str, assets: list[str]) -> list[str]:
    """The targets whose archive or checksum is not among `assets`."""
    have = set(assets)
    return [
        p["target"]
        for p in npm_pack.PLATFORMS
        if not {npm_pack.archive_name(version, p), npm_pack.archive_name(version, p) + ".sha256"} <= have
    ]


def notes(body: str, gone: list[str]) -> str:
    """`body` naming the targets `gone`, or with no such line when none is."""
    body = body.split(MARK)[0].rstrip() + "\n"
    if gone:
        names = ", ".join(f"`{t}`" for t in gone)
        body += f"\n{MARK}\nNot in this release yet: {names}. npm gives such a system the release before until then.\n"
    return body


def main(argv: list[str]) -> int:
    if len(argv) < 4 or argv[1] != "notes":
        print(__doc__, file=sys.stderr)
        return 2
    version, body, assets = argv[2], Path(argv[3]).read_text(encoding="utf-8"), argv[4:]
    gone = missing(version, assets)
    if len(gone) == len(npm_pack.PLATFORMS):
        print("release_assets: no platform is complete: nothing to publish", file=sys.stderr)
        return 1
    sys.stdout.write(notes(body, gone))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
