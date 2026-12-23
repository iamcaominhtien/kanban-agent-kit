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
import release_assets

VERSION = "1.2.3"
ROOT = Path(__file__).resolve().parent.parent


def tar_gz(name, members):
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as t:
        for member, data in members.items():
            info = tarfile.TarInfo(f"{name}/{member}")
            info.size = len(data)
            info.mode = 0o644  # the archive must not decide whether the binary can run
            t.addfile(info, io.BytesIO(data))
    return buf.getvalue()


def zip_file(name, members):
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        for member, data in members.items():
            z.writestr(f"{name}/{member}", data)
    return buf.getvalue()


def members_of(p, drop=None):
    """What a release archive holds for a target: the CLI and the window binary."""
    m = {p["exe"]: f"cli of {p['target']}".encode(), p["app"]: f"app of {p['target']}".encode()}
    m.pop(drop, None)
    return m


def release_dir(tmp, tamper=None, skip=None, drop=None):
    """The files a release holds: one archive and one .sha256 per target."""
    d = Path(tmp) / "assets"
    d.mkdir()
    for p in npm_pack.PLATFORMS:
        if p["target"] == skip:
            continue
        name = f"kanban-kit-v{VERSION}-{p['target']}"
        pack = zip_file if p["archive"] == "zip" else tar_gz
        blob = pack(name, members_of(p, p[drop] if drop else None))
        digest = hashlib.sha256(blob).hexdigest()
        file = f"{name}.{'zip' if p['archive'] == 'zip' else 'tar.gz'}"
        if p["target"] == tamper:
            blob += b"x"
        (d / file).write_bytes(blob)
        (d / f"{file}.sha256").write_text(f"{digest}  {file}\n")
    return d


class NpmPackTest(unittest.TestCase):
    def build(self, published=None, **kw):
        tmp = tempfile.mkdtemp()
        assets = release_dir(tmp, **kw)
        out = Path(tmp) / "out"
        npm_pack.build(VERSION, assets, out, ROOT, published)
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
            self.assertEqual(sorted(f.name for f in (d / "bin").iterdir()), sorted([p["exe"], p["app"]]))
            self.assertEqual((d / "bin" / p["exe"]).read_bytes(), f"cli of {p['target']}".encode())
            self.assertEqual((d / "bin" / p["app"]).read_bytes(), f"app of {p['target']}".encode())

    def test_the_binary_can_be_run_whatever_the_archive_said(self):
        out = self.build()
        for p in npm_pack.PLATFORMS:
            for name in (p["exe"], p["app"]):
                mode = (out / p["package"] / "bin" / name).stat().st_mode
                if sys.platform != "win32":
                    self.assertEqual(mode & 0o111, 0o111, f"{p['package']} {name}")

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

    def test_an_archive_without_the_window_binary_stops_the_build(self):
        # a release made before kanban-kit-app was shipped must not become a package that
        # makes `kanban-kit app` fail
        with self.assertRaises(npm_pack.PackError) as c:
            self.build(drop="app")
        self.assertIn("kanban-kit-app", str(c.exception))

    def test_a_missing_platform_falls_back_to_its_newest_earlier_package(self):
        p = npm_pack.PLATFORMS[0]
        out = self.build(skip=p["target"], published={p["package"]: ["0.9.0", "1.2.1", "0.10.0", "0.0.0-stage", "2.0.0"]})
        meta = json.loads((out / "kanban-kit" / "package.json").read_text())
        self.assertEqual(meta["optionalDependencies"][p["package"]], f"1.2.1 || {VERSION}")
        others = [q["package"] for q in npm_pack.PLATFORMS[1:]]
        self.assertEqual([meta["optionalDependencies"][name] for name in others], [VERSION] * len(others))
        self.assertFalse((out / p["package"]).exists())

    def test_a_missing_platform_with_nothing_to_fall_back_to_stops_the_build(self):
        p = npm_pack.PLATFORMS[0]
        for published in (None, {p["package"]: []}, {p["package"]: ["2.0.0"]}):
            with self.assertRaises(npm_pack.PackError, msg=published) as c:
                self.build(skip=p["target"], published=published)
            self.assertIn(p["target"], str(c.exception))

    def test_an_archive_without_its_checksum_stops_the_build(self):
        tmp = tempfile.mkdtemp()
        assets = release_dir(tmp)
        (assets / f"{npm_pack.archive_name(VERSION, npm_pack.PLATFORMS[0])}.sha256").unlink()
        with self.assertRaises(npm_pack.PackError):
            npm_pack.build(VERSION, assets, Path(tmp) / "out", ROOT, {})

    def test_an_old_release_filled_later_does_not_take_latest_back(self):
        self.assertEqual(npm_pack.dist_tag("1.2.3", ["1.2.2", "1.2.3"]), "latest")
        self.assertEqual(npm_pack.dist_tag("1.2.3", ["1.2.2", "1.10.0"]), "fill")

    def test_the_notes_name_the_missing_platforms_until_they_are_there(self):
        every = [npm_pack.archive_name(VERSION, p) for p in npm_pack.PLATFORMS]
        every += [f"{name}.sha256" for name in every]
        first = npm_pack.PLATFORMS[0]
        partial = [a for a in every if first["target"] not in a]
        self.assertEqual(release_assets.missing(VERSION, partial), [first["target"]])
        said = release_assets.notes("Notes.\n", release_assets.missing(VERSION, partial))
        self.assertIn(first["target"], said)
        self.assertEqual(release_assets.notes(said, release_assets.missing(VERSION, partial)), said)
        self.assertEqual(release_assets.notes(said, release_assets.missing(VERSION, every)), "Notes.\n")
        # an archive without its checksum is not there
        self.assertEqual(release_assets.missing(VERSION, every[:-1]), [npm_pack.PLATFORMS[-1]["target"]])

    def test_the_release_workflow_builds_every_platform_and_npm_asks_about_every_package(self):
        release = (ROOT / ".github/workflows/release.yml").read_text()
        npm = (ROOT / ".github/workflows/npm.yml").read_text()
        for p in npm_pack.PLATFORMS:
            self.assertIn(p["target"], release)
            self.assertIn(p["package"], npm)

    def test_a_version_that_is_not_a_release_number_is_refused(self):
        for bad in ["v1.2.3", "1.2", "1.2.3-rc1", ""]:
            with self.assertRaises(npm_pack.PackError, msg=bad):
                npm_pack.build(bad, Path("."), Path("."), ROOT)


if __name__ == "__main__":
    unittest.main()
