"""The npm packages: one per platform holding the binary of a release, and the main one that
picks the right one. Built from the archives a release already has.

Run with: python3 -m unittest discover -s tools -p 'test_*.py'
"""

import hashlib
import io
import json
import sys
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import npm_pack

VERSION = "1.2.3"
ROOT = Path(__file__).resolve().parent.parent


def tar_gz(name, member, data):
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as t:
        info = tarfile.TarInfo(f"{name}/{member}")
        info.size = len(data)
        info.mode = 0o644  # the archive must not decide whether the binary can run
        t.addfile(info, io.BytesIO(data))
    return buf.getvalue()


def zip_file(name, member, data):
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr(f"{name}/{member}", data)
    return buf.getvalue()


def release_dir(tmp, tamper=None, skip=None):
    """The files a release holds: one archive and one .sha256 per target."""
    d = Path(tmp) / "assets"
    d.mkdir()
    for p in npm_pack.PLATFORMS:
        if p["target"] == skip:
            continue
        name = f"kanban-kit-v{VERSION}-{p['target']}"
        data = f"binary of {p['target']}".encode()
        pack = zip_file if p["archive"] == "zip" else tar_gz
        blob = pack(name, p["exe"], data)
        digest = hashlib.sha256(blob).hexdigest()
        file = f"{name}.{'zip' if p['archive'] == 'zip' else 'tar.gz'}"
        if p["target"] == tamper:
            blob += b"x"
        (d / file).write_bytes(blob)
        (d / f"{file}.sha256").write_text(f"{digest}  {file}\n")
    return d


class NpmPackTest(unittest.TestCase):
    def build(self, **kw):
        tmp = tempfile.mkdtemp()
        assets = release_dir(tmp, **kw)
        out = Path(tmp) / "out"
        npm_pack.build(VERSION, assets, out, ROOT)
        return out

    def test_each_platform_package_holds_its_binary_and_only_runs_on_that_platform(self):
        out = self.build()
        for p in npm_pack.PLATFORMS:
            d = out / p["package"]
            meta = json.loads((d / "package.json").read_text())
            self.assertEqual(meta["name"], p["package"])
            self.assertEqual(meta["version"], VERSION)
            self.assertEqual(meta["os"], [p["os"]])
            self.assertEqual(meta["cpu"], [p["cpu"]])
            exe = d / "bin" / p["exe"]
            self.assertEqual(exe.read_bytes(), f"binary of {p['target']}".encode())

    def test_the_binary_can_be_run_whatever_the_archive_said(self):
        out = self.build()
        for p in npm_pack.PLATFORMS:
            mode = (out / p["package"] / "bin" / p["exe"]).stat().st_mode
            if sys.platform != "win32":
                self.assertEqual(mode & 0o111, 0o111, p["package"])

    def test_the_main_package_asks_for_every_platform_at_the_same_version(self):
        out = self.build()
        meta = json.loads((out / "kanban-kit" / "package.json").read_text())
        self.assertEqual(meta["version"], VERSION)
        self.assertEqual(
            meta["optionalDependencies"],
            {p["package"]: VERSION for p in npm_pack.PLATFORMS},
        )
        self.assertEqual(meta["bin"], {"kanban-kit": "bin/kanban-kit.js"})
        self.assertTrue((out / "kanban-kit" / "bin" / "kanban-kit.js").is_file())
        self.assertTrue((out / "kanban-kit" / "LICENSE").is_file())
        self.assertFalse((out / "kanban-kit" / "test").exists())

    def test_no_package_is_named_after_the_node_platform_win32(self):
        # npm refused `kanban-kit-win32-x64` as spam (403, "Package name triggered spam
        # detection"); the launcher still maps Node's `win32` to the package
        for p in npm_pack.PLATFORMS:
            self.assertNotIn("win32", p["package"])
        self.assertIn("kanban-kit-windows-x64", [p["package"] for p in npm_pack.PLATFORMS])

    def test_the_launcher_and_the_tool_agree_on_the_platform_packages(self):
        launcher = (ROOT / "npm/kanban-kit/bin/kanban-kit.js").read_text()
        for p in npm_pack.PLATFORMS:
            self.assertIn(f"'{p['os']}-{p['cpu']}': '{p['package']}'", launcher)

    def test_an_archive_that_does_not_match_its_checksum_stops_the_build(self):
        target = npm_pack.PLATFORMS[0]["target"]
        with self.assertRaises(npm_pack.PackError) as c:
            self.build(tamper=target)
        self.assertIn("checksum", str(c.exception))

    def test_a_release_missing_a_platform_stops_the_build(self):
        target = npm_pack.PLATFORMS[-1]["target"]
        with self.assertRaises(npm_pack.PackError) as c:
            self.build(skip=target)
        self.assertIn(target, str(c.exception))

    def test_a_version_that_is_not_a_release_number_is_refused(self):
        for bad in ["v1.2.3", "1.2", "1.2.3-rc1", ""]:
            with self.assertRaises(npm_pack.PackError, msg=bad):
                npm_pack.build(bad, Path("."), Path("."), ROOT)


if __name__ == "__main__":
    unittest.main()
