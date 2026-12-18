"""Tests of the design-compare tool: it must tell a right layout from a wrong one, and it must not
be bendable (constants, manifest, no board read by the app).

Run with: python3 -m unittest discover -s tools -p 'test_*.py'
"""

import io
import json
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import design_compare as dc

BOARDS = dc.DESIGN / "boards"


def board_array(name):
    return np.asarray(Image.open(BOARDS / f"{name}.png").convert("RGB"))


def shifted(arr, d):
    out = np.full_like(arr, 255)
    out[d:, d:] = arr[:-d, :-d]
    return out


class Shot:
    """A temp shot folder holding NAME.png and NAME.layout.json built from a board's own files."""

    def __init__(self, name, arr=None, cards=None, size=None):
        self.name = name
        self.dir = Path(tempfile.mkdtemp(prefix="dc-test-"))
        arr = board_array(name) if arr is None else arr
        img = Image.fromarray(arr)
        if size:
            img = img.resize(size)
        img.save(self.dir / f"{name}.png")
        if cards is None:
            rects = json.loads((BOARDS / f"{name}.rects.json").read_text(encoding="utf-8"))["rects"]
            cards = [{k: c[k] for k in "xywh"} for c in dc.board_cards(rects)]
        (self.dir / f"{name}.layout.json").write_text(json.dumps({"cards": cards}), encoding="utf-8")

    def run(self, *regions):
        out = io.StringIO()
        err = io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = dc.main([self.name, str(self.dir)] + [f"--region={r}" for r in regions])
        return code, out.getvalue(), err.getvalue()

    def close(self):
        shutil.rmtree(self.dir, ignore_errors=True)


def number(text, key):
    return float(text.split(f"{key}=")[1].split()[0])


class CompareTests(unittest.TestCase):
    def shot(self, *a, **k):
        s = Shot(*a, **k)
        self.addCleanup(s.close)
        return s

    def cards_of(self, name):
        rects = json.loads((BOARDS / f"{name}.rects.json").read_text(encoding="utf-8"))["rects"]
        return [{k: c[k] for k in "xywh"} for c in dc.board_cards(rects)]

    def test_board_against_itself_is_perfect(self):
        for name in ("Overview", "Loaded", "States"):
            code, out, _ = self.shot(name).run()
            n = len(self.cards_of(name))
            self.assertEqual(code, 0, out)
            self.assertIn(f"{name} whole=1.000", out)
            self.assertIn(f"cards matched={n}/{n}", out)
            self.assertIn(f"{name} PASS", out)

    def test_writes_compare_and_diff_pictures(self):
        s = self.shot("Overview")
        s.run()
        with Image.open(s.dir / "Overview.compare.png") as im:
            self.assertEqual(im.size, (2880, 810))
        with Image.open(s.dir / "Overview.diff.png") as im:
            self.assertEqual(im.size, (1440, 810))

    def test_overview_shift_scores(self):
        a = board_array("Overview")
        self.assertGreaterEqual(dc.whole_score(a, shifted(a, 2)), 0.99)
        self.assertLess(dc.whole_score(a, shifted(a, 8)), 0.90)
        # the numbers recorded in the work log of T02 (contract text: 0.994, 0.885, 0.716, Loaded 0.948)
        self.assertAlmostEqual(dc.whole_score(a, shifted(a, 2)), 0.994, delta=0.02)
        self.assertAlmostEqual(dc.whole_score(a, shifted(a, 4)), 0.885, delta=0.02)
        self.assertAlmostEqual(dc.whole_score(a, shifted(a, 8)), 0.716, delta=0.02)
        b = board_array("Loaded")
        self.assertAlmostEqual(dc.whole_score(b, shifted(b, 4)), 0.948, delta=0.02)

    def test_shifted_8px_fails_the_verdict(self):
        code, out, _ = self.shot("Overview", arr=shifted(board_array("Overview"), 8)).run()
        self.assertEqual(code, 1)
        self.assertLess(number(out, "whole"), 0.90)
        self.assertIn("Overview FAIL", out)

    def test_against_another_board_is_low(self):
        code, out, _ = self.shot("Overview", arr=board_array("Settings")).run()
        self.assertLess(number(out, "whole"), 0.70)
        self.assertEqual(code, 1)

    def test_missing_card_fails(self):
        cards = self.cards_of("Overview")
        code, out, _ = self.shot("Overview", cards=cards[:-1]).run()
        self.assertIn(f"cards matched={len(cards) - 1}/{len(cards)}", out)
        self.assertEqual(code, 1)
        self.assertIn("Overview FAIL", out)

    def test_card_moved_5px_fails_3px_passes(self):
        cards = self.cards_of("Overview")
        moved = [dict(c) for c in cards]
        moved[0]["x"] += 5
        code, out, _ = self.shot("Overview", cards=moved).run()
        self.assertEqual(code, 1, out)
        self.assertIn(f"cards matched={len(cards) - 1}/{len(cards)}", out)
        near = [dict(c) for c in cards]
        near[0]["x"] += 3
        near[1]["h"] -= 3
        code, out, _ = self.shot("Overview", cards=near).run()
        self.assertEqual(code, 0, out)
        self.assertIn(f"cards matched={len(cards)}/{len(cards)}", out)
        # The contract line is exactly `NAME cards matched=K/N`: no suffix when the counts agree.
        self.assertIn(f"Overview cards matched={len(cards)}/{len(cards)}\n", out + "\n")
        self.assertNotIn("app drew", out)

    def test_extra_card_fails(self):
        cards = self.cards_of("Overview")
        code, out, _ = self.shot("Overview", cards=cards + [{"x": 300, "y": 300, "w": 160, "h": 70}]).run()
        self.assertEqual(code, 1)
        self.assertIn(f"cards matched={len(cards)}/{len(cards)}", out)
        self.assertIn("app drew", out)
        self.assertIn("Overview FAIL", out)

    def test_card_definition_and_constants(self):
        self.assertEqual((dc.TILE, dc.TOLERANCE, dc.CARD_TOLERANCE, dc.PASS_LIMIT), (20, 24, 4, 0.90))
        self.assertEqual((dc.CARD_MIN_W, dc.CARD_MIN_H, dc.CARD_MAX_W), (150, 60, 1400))
        rects = [
            {"x": 0, "y": 0, "w": 150, "h": 60, "shadow": "s"},  # a card
            {"x": 0, "y": 0, "w": 149, "h": 60, "shadow": "s"},  # too narrow
            {"x": 0, "y": 0, "w": 150, "h": 59, "shadow": "s"},  # too low
            {"x": 0, "y": 0, "w": 1400, "h": 60, "shadow": "s"},  # too wide (must be under 1400)
            {"x": 0, "y": 0, "w": 300, "h": 100},  # no shadow
        ]
        self.assertEqual(len(dc.board_cards(rects)), 1)

    def test_regions(self):
        s = self.shot("Overview")
        code, out, _ = s.run("0,0,1440,100", "0,0,240,810")
        self.assertEqual(code, 0, out)
        self.assertEqual(out.count("whole=1.000"), 2)
        self.assertIn("Overview shell PASS", out)
        for bad in ("0,0,100,100", "0,0,1440,810", "1,0,1440,100"):
            code, out, err = s.run(bad)
            self.assertEqual(code, 2, bad)
            self.assertIn("--region is accepted only for", err)

    def test_region_is_only_for_the_overview_shell_check(self):
        s = self.shot("Sessions")
        code, out, err = s.run("0,0,1440,100")
        self.assertEqual(code, 2)
        self.assertIn("only for the shell check", err)
        self.assertNotIn("PASS", out)
        ok = self.shot("Overview")
        code, out, _ = ok.run("0,0,1440,100")
        self.assertEqual(code, 0)
        self.assertIn("Overview shell PASS", out)
        self.assertNotIn("Overview PASS", out)

    def test_a_malformed_layout_file_exits_2(self):
        s = self.shot("Overview")
        for bad in ("not json", "{}", '{"cards": [{"x": 1}]}'):
            (s.dir / "Overview.layout.json").write_text(bad, encoding="utf-8")
            code, _, err = s.run()
            self.assertEqual(code, 2, bad)
            self.assertIn("layout", err)

    def test_unreadable_pictures_exit_2(self):
        s = self.shot("Overview")
        for junk in (b"", b"not a picture", (s.dir / "Overview.png").read_bytes()[:200]):
            (s.dir / "Overview.png").write_bytes(junk)
            code, _, err = s.run()
            self.assertEqual(code, 2)
            self.assertIn("cannot be read", err)

    def test_a_negative_card_size_exits_2(self):
        s = self.shot("Overview", cards=[{"x": 10, "y": 10, "w": 200, "h": -5}])
        self.assertEqual(s.run()[0], 2)

    def test_every_bad_region_names_the_two_allowed_ones(self):
        s = self.shot("Overview")
        for bad in ("abc", "1,2,3", "0,0,1440", "-1,0,1440,100", "0,0,240,811"):
            code, _, err = s.run(bad)
            self.assertEqual(code, 2, bad)
            self.assertIn("0,0,1440,100", err)
            self.assertIn("0,0,240,810", err)

    def test_argument_mistakes_exit_2_and_name_the_regions(self):
        for argv in (["Overview", tempfile.gettempdir(), "--region"], ["Overview", tempfile.gettempdir(), "--bogus"], ["--region=1,2,3,4"]):
            err = io.StringIO()
            with redirect_stderr(err):
                code = dc.main(argv)
            self.assertEqual(code, 2, argv)
            self.assertIn("0,0,1440,100", err.getvalue())

    def test_the_limit_is_inclusive_and_exact(self):
        # 2880 tiles: 288 wrong is exactly 0.90 and passes; 289 wrong is 0.8997, prints 0.900 and fails
        board = board_array("Overview")
        wrong = []
        for r in range(40):
            for c in range(72):
                t = board[r * 20 : r * 20 + 20, c * 20 : c * 20 + 20].mean(axis=(0, 1))
                if (np.abs((255 - t) - t) > 40).any():
                    wrong.append((r, c))
        self.assertGreater(len(wrong), 300)
        for n, verdict in ((288, 0), (289, 1)):
            app = board.copy()
            for r, c in wrong[:n]:
                app[r * 20 : r * 20 + 20, c * 20 : c * 20 + 20] = 255 - app[r * 20 : r * 20 + 20, c * 20 : c * 20 + 20]
            code, out, _ = self.shot("Overview", arr=app).run()
            self.assertEqual(number(out, "whole"), 0.9, out)
            self.assertEqual(code, verdict, (n, out))

    def test_region_scores_only_its_tiles(self):
        a = board_array("Overview")
        b = a.copy()
        b[300:700, 300:1300] = 0  # the content area is wrong; the top bar and the rail are untouched
        self.assertEqual(dc.whole_score(a, b, (0, 0, 1440, 100)), 1.0)
        self.assertEqual(dc.whole_score(a, b, (0, 0, 240, 810)), 1.0)
        self.assertLess(dc.whole_score(a, b), 0.9)

    def test_wrong_picture_size_exits_2_and_names_both_sizes(self):
        code, out, err = self.shot("Overview", size=(1000, 600)).run()
        self.assertEqual(code, 2)
        self.assertIn("1000x600", err)
        self.assertIn("1440x810", err)

    def test_missing_board_and_missing_shot_exit_2(self):
        with tempfile.TemporaryDirectory() as t:
            design = Path(t) / "design"
            shutil.copytree(dc.DESIGN / "boards", design / "boards")
            shutil.copy(dc.MANIFEST, design / "MANIFEST.sha256")
            (design / "boards" / "Overview.png").unlink()
            s = self.shot("Overview")
            with self.assertRaises(dc.UsageError) as cm:
                dc.run("Overview", s.dir, design=design, out=lambda *_: None)
            self.assertIn("Overview.png", str(cm.exception))
        code = dc.main(["Overview", str(Path(tempfile.gettempdir()) / "dc-no-such-dir")])
        self.assertEqual(code, 2)

    def test_unknown_screen_exits_2_and_lists_the_names(self):
        err = io.StringIO()
        with redirect_stderr(err):
            code = dc.main(["Nope", tempfile.gettempdir()])
        self.assertEqual(code, 2)
        for n in dc.SCREENS:
            self.assertIn(n, err.getvalue())
        self.assertEqual(len(dc.SCREENS), 23)


class GateCannotBeBentTests(unittest.TestCase):
    def test_manifest_covers_every_board_and_matches(self):
        entries = dc.manifest_entries()
        self.assertEqual(len(entries), 48)
        self.assertEqual(dc.check_manifest(), [])

    def test_manifest_fails_when_one_byte_changes(self):
        with tempfile.TemporaryDirectory() as t:
            design = Path(t) / "design"
            shutil.copytree(dc.DESIGN / "boards", design / "boards")
            shutil.copy(dc.MANIFEST, design / "MANIFEST.sha256")
            self.assertEqual(dc.check_manifest(design), [])
            p = design / "boards" / "Overview.rects.json"
            data = bytearray(p.read_bytes())
            data[-2] ^= 1
            p.write_bytes(bytes(data))
            self.assertEqual(dc.check_manifest(design), ["boards/Overview.rects.json"])
            data[-2] ^= 1  # back to the original byte
            p.write_bytes(bytes(data))
            (design / "boards" / "Extra.png").write_bytes(b"x")
            self.assertEqual(dc.check_manifest(design), ["boards/Extra.png (not in the manifest)"])
            (design / "boards" / "Extra.png").unlink()
            data[-2] ^= 1
            p.write_bytes(bytes(data))
            with self.assertRaises(dc.UsageError):
                dc.run("Overview", t, design=design, out=lambda *_: None)

    def test_a_source_file_reading_the_board_folder_fails(self):
        with tempfile.TemporaryDirectory() as t:
            src = Path(t) / "src"
            src.mkdir()
            (src / "ok.rs").write_text("fn main() {}\n", encoding="utf-8")
            self.assertEqual(dc.check_no_board_read(src), [])
            (src / "bad.rs").write_text('const P: &str = "design/' + 'boards/Overview.png";\n', encoding="utf-8")
            self.assertEqual(dc.check_no_board_read(src), [str(src / "bad.rs")])

    def test_the_app_source_does_not_read_the_boards(self):
        self.assertEqual(dc.check_no_board_read(), [])


if __name__ == "__main__":
    unittest.main()
