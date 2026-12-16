#!/usr/bin/env python3
"""Build the npm packages of a release from the archives the release already holds.

    npm_pack.py build VERSION ASSETS_DIR OUT_DIR

One package per platform (`kanban-kit-darwin-arm64`, ...) holds both binaries (`kanban-kit` and
the usage window `kanban-kit-app`, side by side in `bin/`, where `kanban-kit app` looks for it)
and says which os and cpu it runs on; the main package `kanban-kit` holds the launcher and lists them all as
optional dependencies, so npm installs only the one that fits. Every archive is checked
against its `.sha256` before the binaries are taken out of it.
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


def _binaries(p, version, assets):
    """The two binaries of a platform, as {file name: bytes}, taken from its checked archive."""
    name = f"kanban-kit-v{version}-{p['target']}"
    file = assets / f"{name}.{p['archive']}"
    sums = assets / f"{file.name}.sha256"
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


def build(version, assets, out, root):
    """Write every package under `out`; `root` is the repository."""
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise PackError(f"{version!r} is not a release number like 1.2.3")
    assets, out, root = Path(assets), Path(out), Path(root)
    if out.exists():
        shutil.rmtree(out)
    for p in PLATFORMS:
        found = _binaries(p, version, assets)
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
    main = out / "kanban-kit"
    shutil.copytree(
        root / "npm" / "kanban-kit",
        main,
        ignore=shutil.ignore_patterns("test", "package.json"),
    )
    meta = json.loads((root / "npm/kanban-kit/package.json").read_text())
    meta["version"] = version
    meta["optionalDependencies"] = {p["package"]: version for p in PLATFORMS}
    _write_json(main / "package.json", meta)
    shutil.copy(root / "LICENSE", main / "LICENSE")
    return out


def main(argv):
    if len(argv) != 5 or argv[1] != "build":
        print(__doc__, file=sys.stderr)
        return 2
    try:
        out = build(argv[2], argv[3], argv[4], Path(__file__).resolve().parent.parent)
    except PackError as e:
        print(f"npm_pack: {e}", file=sys.stderr)
        return 1
    print(f"wrote {len(PLATFORMS) + 1} packages in {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
