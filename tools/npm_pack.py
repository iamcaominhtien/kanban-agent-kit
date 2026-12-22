#!/usr/bin/env python3
"""Build the npm packages of a release from the archives the release already holds.

    npm_pack.py build VERSION ASSETS_DIR OUT_DIR [PUBLISHED_JSON]
    npm_pack.py tag VERSION VERSIONS_JSON

One package per platform (`kanban-kit-darwin-arm64`, ...) holds both binaries (`kanban-kit` and
the usage window `kanban-kit-app`, side by side in `bin/`, where `kanban-kit app` looks for it)
and says which os and cpu it runs on; the main package `kanban-kit` holds the launcher and lists them all as
optional dependencies, so npm installs only the one that fits. Every archive is checked
against its `.sha256` before the binaries are taken out of it.

A platform the release holds nothing for gets no package, and the main package then accepts the
newest earlier one (PUBLISHED_JSON: package name to its versions on npm) until this one is published.
`tag` prints the npm tag to publish a package under, given its versions on npm.
"""

import hashlib
import io
import json
import re
import shutil
import sys
import tarfile
import zipfile
from pathlib import Path

REPO = "https://github.com/iamcaominhtien/kanban-agent-kit"
DESCRIPTION = (
    "Show what Claude Code loads at the start of a session and switch plugins, MCP servers, "
    "skills and agents on or off"
)

PLATFORMS = [
    {"target": "aarch64-apple-darwin", "os": "darwin", "cpu": "arm64", "exe": "kanban-kit", "app": "kanban-kit-app", "archive": "tar.gz"},
    {"target": "x86_64-apple-darwin", "os": "darwin", "cpu": "x64", "exe": "kanban-kit", "app": "kanban-kit-app", "archive": "tar.gz"},
    {"target": "x86_64-unknown-linux-gnu", "os": "linux", "cpu": "x64", "exe": "kanban-kit", "app": "kanban-kit-app", "archive": "tar.gz"},
    {"target": "x86_64-pc-windows-msvc", "os": "win32", "cpu": "x64", "exe": "kanban-kit.exe", "app": "kanban-kit-app.exe", "archive": "zip"},
]
# npm refused `kanban-kit-win32-x64` as spam, so the Windows package is named `windows`; the
# launcher maps Node's `win32` to it.
_NAME = {"win32": "windows"}
for _p in PLATFORMS:
    _p["package"] = f"kanban-kit-{_NAME.get(_p['os'], _p['os'])}-{_p['cpu']}"


class PackError(Exception):
    pass


def archive_name(version, p):
    """The archive a release holds for the platform `p`."""
    return f"kanban-kit-v{version}-{p['target']}.{p['archive']}"


def _number(version):
    """`version` as numbers, or None when it is not a release number like 1.2.3."""
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        return None
    return tuple(int(part) for part in version.split("."))


def dist_tag(version, published):
    """The npm tag to publish `version` under, `published` being the versions of that
    package on npm: a platform filled after a later release must not take `latest` back."""
    newer = any((_number(v) or (0,)) > _number(version) for v in published)
    return "fill" if newer else "latest"


def _fallback(p, version, published):
    """What the main package asks for while `p` has no binary of `version`: that version
    once it is on npm, and until then the newest one there is."""
    older = [v for v in published.get(p["package"], []) if _number(v) and _number(v) < _number(version)]
    if not older:
        raise PackError(
            f"the release has no {archive_name(version, p)} and npm has no earlier {p['package']}: "
            "that system would get no binary"
        )
    return f"{max(older, key=_number)} || {version}"


def _binaries(p, version, assets):
    """The two binaries of a platform, as {file name: bytes}, taken from its checked archive.
    None when the release holds nothing for it."""
    name = f"kanban-kit-v{version}-{p['target']}"
    file = assets / archive_name(version, p)
    sums = assets / f"{file.name}.sha256"
    if not file.is_file() and not sums.is_file():
        return None
    for f in (file, sums):
        if not f.is_file():
            raise PackError(f"the release has no {f.name} (target {p['target']})")
    want = sums.read_text().split()[0].lower()
    blob = file.read_bytes()
    if hashlib.sha256(blob).hexdigest() != want:
        raise PackError(f"{file.name} does not match its checksum")
    found = {}
    for exe in (p["exe"], p["app"]):
        member = f"{name}/{exe}"
        try:
            if p["archive"] == "zip":
                with zipfile.ZipFile(io.BytesIO(blob)) as z:
                    found[exe] = z.read(member)
            else:
                with tarfile.open(fileobj=io.BytesIO(blob), mode="r:gz") as t:
                    f = t.extractfile(member)
                    if f is None:
                        raise KeyError(member)
                    found[exe] = f.read()
        except KeyError:
            raise PackError(f"{file.name} has no {member}") from None
    return found


def _write_json(path, data):
    path.write_text(json.dumps(data, indent=2) + "\n")


def build(version, assets, out, root, published=None):
    """Write the packages under `out` of the platforms the release holds, and the main one;
    `root` is the repository. `published` maps a package to its versions on npm, needed
    when a platform is not in the release. Returns `out`."""
    if _number(version) is None:
        raise PackError(f"{version!r} is not a release number like 1.2.3")
    assets, out, root = Path(assets), Path(out), Path(root)
    if out.exists():
        shutil.rmtree(out)
    wanted = {}
    for p in PLATFORMS:
        found = _binaries(p, version, assets)
        if found is None:
            wanted[p["package"]] = _fallback(p, version, published or {})
            continue
        wanted[p["package"]] = version
        d = out / p["package"]
        (d / "bin").mkdir(parents=True)
        for name, data in found.items():
            exe = d / "bin" / name
            exe.write_bytes(data)
            exe.chmod(0o755)
        _write_json(
            d / "package.json",
            {
                "name": p["package"],
                "version": version,
                "description": f"The kanban-kit and kanban-kit-app binaries for {p['os']} {p['cpu']}. Install `kanban-kit`, not this.",
                "license": "MIT",
                "repository": {"type": "git", "url": f"git+{REPO}.git"},
                "os": [p["os"]],
                "cpu": [p["cpu"]],
                "files": ["bin"],
            },
        )
        shutil.copy(root / "LICENSE", d / "LICENSE")
    if all(spec != version for spec in wanted.values()):
        raise PackError(f"the release v{version} holds no platform")
    main = out / "kanban-kit"
    shutil.copytree(
        root / "npm" / "kanban-kit",
        main,
        ignore=shutil.ignore_patterns("test", "package.json"),
    )
    meta = json.loads((root / "npm/kanban-kit/package.json").read_text())
    meta["version"] = version
    meta["optionalDependencies"] = wanted
    _write_json(main / "package.json", meta)
    shutil.copy(root / "LICENSE", main / "LICENSE")
    return out


def main(argv):
    if len(argv) == 4 and argv[1] == "tag":
        print(dist_tag(argv[2], json.loads(argv[3])))
        return 0
    if len(argv) not in (5, 6) or argv[1] != "build":
        print(__doc__, file=sys.stderr)
        return 2
    try:
        published = json.loads(Path(argv[5]).read_text()) if len(argv) == 6 else None
        out = build(argv[2], argv[3], argv[4], Path(__file__).resolve().parent.parent, published)
    except PackError as e:
        print(f"npm_pack: {e}", file=sys.stderr)
        return 1
    print(f"wrote {sum(1 for d in out.iterdir())} packages in {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
