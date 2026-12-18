#!/usr/bin/env python3
"""Measure how close a screen of the usage app is to its design board.

    python3 tools/design_compare.py NAME DIR
    python3 tools/design_compare.py Overview DIR --region 0,0,1440,100 --region 0,0,240,810
    python3 tools/design_compare.py --check-manifest
    python3 tools/design_compare.py --check-src

`kanban-kit-app --sample --screen NAME --shot DIR` writes `DIR/NAME.png` (1440x810) and
`DIR/NAME.layout.json` (every `card` the screen drew). This tool reads both, the board picture
`crates/kit-app/design/boards/NAME.png` and `NAME.rects.json`, and prints

    NAME whole=0.NNN             share of 20 px tiles whose mean colour is within 24 per channel
    NAME cards matched=K/N       board cards found in the app drawing, within 4 px on x, y, w, h
    NAME ink=0.NNN (card label)  information only: which card's contents differ most
    NAME PASS|FAIL               whole >= 0.90 and cards matched N/N and exactly N app cards

and writes `DIR/NAME.compare.png` (board left, app right) and `DIR/NAME.diff.png`.
Exit codes: 0 PASS, 1 FAIL, 2 usage error.

The numbers below are constants on purpose: `tools/test_design_compare.py` pins them, and the
manifest of the board files is checked on every run, so the gate cannot be loosened quietly.
"""

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DESIGN = ROOT / "crates" / "kit-app" / "design"
MANIFEST = DESIGN / "MANIFEST.sha256"
APP_SRC = ROOT / "crates" / "kit-app" / "src"

WIDTH, HEIGHT = 1440, 810
TILE = 20  # px, whole-screen tiles
TOLERANCE = 24  # per channel, mean colour of a tile
CARD_TOLERANCE = 4  # px on each of x, y, w, h
PASS_LIMIT = 0.90
CARD_MIN_W, CARD_MIN_H, CARD_MAX_W = 150, 60, 1400  # a "card" of the board (it also has a shadow)
INK_TILE = 8
INK_MARGIN = 12

SCREENS = [
    "Overview", "Projects", "Sessions", "SessionV2", "Usage", "Loaded", "Context",
    "Insights", "Live", "Settings", "States", "Palette", "Turnoff", "AiRun",
    "SessionV2Token", "Agent", "AgentIdle", "SessionNone", "LogFiltered", "LogExpanded",
    "LogEmpty", "LogDebug", "LogLoading",
]
# `--region` exists only for the shell check of T02: the top bar and the rail of Overview.
ALLOWED_REGIONS = [(0, 0, 1440, 100), (0, 0, 240, 810)]
SHELL_BOARD = "Overview"
BOARD_READ_NEEDLE = "design" + "/" + "boards"


class UsageError(Exception):
    """A call or an input that is wrong: exit code 2."""


# ---------------------------------------------------------------- manifest and source checks

def manifest_entries(design=DESIGN):
    path = Path(design) / "MANIFEST.sha256"
    if not path.is_file():
        raise UsageError(f"manifest missing: {path}")
    entries = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.strip():
            digest, name = line.split(None, 1)
            entries[name.strip().lstrip("*")] = digest
    return entries


def write_manifest(design=DESIGN):
    design = Path(design)
    lines = []
    for p in sorted((design / "boards").iterdir()):
        if p.suffix in (".png", ".json"):
            lines.append(f"{hashlib.sha256(p.read_bytes()).hexdigest()}  boards/{p.name}")
    (design / "MANIFEST.sha256").write_text("\n".join(lines) + "\n", encoding="utf-8")


def check_manifest(design=DESIGN):
    """Names of the board files whose sha256 differs from the manifest (or are missing)."""
    design = Path(design)
    bad = []
    entries = manifest_entries(design)
    # a board file that the manifest does not list is as wrong as one that changed
    for p in sorted((design / "boards").iterdir()):
        if p.suffix in (".png", ".json") and f"boards/{p.name}" not in entries:
            bad.append(f"boards/{p.name} (not in the manifest)")
    for name, digest in entries.items():
        p = design / name
        if not p.is_file() or hashlib.sha256(p.read_bytes()).hexdigest() != digest:
            bad.append(name)
    return bad


def check_no_board_read(src=APP_SRC):
    """Files under the app source that mention the board folder: the app must not draw a board."""
    hits = []
    for p in sorted(Path(src).rglob("*")):
        if p.is_file() and p.suffix in (".rs", ".toml", ".md", ".json", ".txt"):
            if BOARD_READ_NEEDLE in p.read_text(encoding="utf-8", errors="replace"):
                hits.append(str(p))
    return hits


# ---------------------------------------------------------------- loading

def load_pictures(name, shot_dir, design=DESIGN):
    import numpy as np
    from PIL import Image

    board_png = Path(design) / "boards" / f"{name}.png"
    board_rects = Path(design) / "boards" / f"{name}.rects.json"
    app_png = Path(shot_dir) / f"{name}.png"
    app_layout = Path(shot_dir) / f"{name}.layout.json"
    for p in (board_png, board_rects):
        if not p.is_file():
            raise UsageError(f"board file missing: {p}")
    for p in (app_png, app_layout):
        if not p.is_file():
            raise UsageError(f"app file missing: {p} (run kanban-kit-app --sample --screen {name} --shot {shot_dir})")
    try:
        board_img = Image.open(board_png).convert("RGB")
        app_img = Image.open(app_png).convert("RGB")
    except (OSError, ValueError) as e:
        raise UsageError(f"a picture cannot be read ({board_png} or {app_png}): {e}")
    for label, img in (("board", board_img), ("app", app_img)):
        if img.size != (WIDTH, HEIGHT):
            raise UsageError(
                f"picture size is not {WIDTH}x{HEIGHT}: board {board_img.size[0]}x{board_img.size[1]}, "
                f"app {app_img.size[0]}x{app_img.size[1]} ({label} is the one that differs)"
            )
    rects = json.loads(board_rects.read_text(encoding="utf-8"))["rects"]
    try:
        layout = json.loads(app_layout.read_text(encoding="utf-8"))
        cards = layout["cards"]
        for c in cards:
            for k in "xywh":
                float(c[k])
            if float(c["w"]) < 0 or float(c["h"]) < 0:
                raise ValueError("a card has a negative size")
    except (ValueError, KeyError, TypeError) as e:
        raise UsageError(f"{app_layout} is not a layout file ({{\"cards\": [{{x, y, w, h}}, ...]}}): {e!r}")
    return np.asarray(board_img, dtype=np.float64), np.asarray(app_img, dtype=np.float64), rects, cards


# ---------------------------------------------------------------- the three numbers

def tile_means(arr, size, x0=0, y0=0, w=WIDTH, h=HEIGHT):
    """Mean colour of every whole `size` px tile inside the region; shape (rows, cols, 3)."""
    cols, rows = w // size, h // size
    sub = arr[y0 : y0 + rows * size, x0 : x0 + cols * size]
    return sub.reshape(rows, size, cols, size, 3).mean(axis=(1, 3))


def whole_score(board, app, region=None):
    """Share of tiles whose mean colour differs by at most TOLERANCE in every channel."""
    import numpy as np

    x, y, w, h = region or (0, 0, WIDTH, HEIGHT)
    a, b = tile_means(board, TILE, x, y, w, h), tile_means(app, TILE, x, y, w, h)
    ok = (np.abs(a - b) <= TOLERANCE).all(axis=2)
    return float(ok.mean())


def board_cards(rects):
    return [
        r for r in rects
        if "shadow" in r and r["w"] >= CARD_MIN_W and r["h"] >= CARD_MIN_H and r["w"] < CARD_MAX_W
    ]


def match_cards(board, app_cards):
    """(matched, mismatched board cards, unmatched app cards). Each board card takes the nearest app card."""
    free = list(range(len(app_cards)))
    matched, missed = 0, []
    for card in board:
        if not free:
            missed.append(card)
            continue
        near = min(free, key=lambda i: sum(abs(app_cards[i][k] - card[k]) for k in "xywh"))
        if all(abs(app_cards[near][k] - card[k]) <= CARD_TOLERANCE for k in "xywh"):
            matched += 1
            free.remove(near)
        else:
            missed.append(card)
    return matched, missed, [app_cards[i] for i in free]


def parse_rgb(text):
    nums = re.findall(r"[\d.]+", text or "")
    return tuple(float(n) for n in nums[:3]) if len(nums) >= 3 else None


def ink_score(board, app, cards):
    """(lowest share, label). Information only; see the module text."""
    import numpy as np

    lowest, label = 1.0, "no cards"
    seen = False
    for card in cards:
        bg = parse_rgb(card.get("bg"))
        if bg is None:
            continue
        x0, y0 = int(card["x"] + INK_MARGIN), int(card["y"] + INK_MARGIN)
        x1, y1 = int(card["x"] + card["w"] - INK_MARGIN), int(card["y"] + card["h"] - INK_MARGIN)
        w, h = x1 - x0, y1 - y0
        if w < INK_TILE or h < INK_TILE:
            continue
        a, b = tile_means(board, INK_TILE, x0, y0, w, h), tile_means(app, INK_TILE, x0, y0, w, h)
        inked = (np.abs(a - np.array(bg)) > TOLERANCE).any(axis=2)
        if not inked.any():
            continue
        agree = (np.abs(a - b) <= TOLERANCE).all(axis=2)
        share = float((inked & agree).sum() / inked.sum())
        if not seen or share < lowest:
            seen, lowest, label = True, share, card.get("label", "card")
    return lowest, label


# ---------------------------------------------------------------- pictures

def write_pictures(name, shot_dir, board, app, missed, extra):
    import numpy as np
    from PIL import Image, ImageDraw

    b8, a8 = board.astype("uint8"), app.astype("uint8")
    side = np.concatenate([b8, a8], axis=1)
    Image.fromarray(side).save(Path(shot_dir) / f"{name}.compare.png")

    diff = a8.copy()
    bt, at = tile_means(board, TILE), tile_means(app, TILE)
    bad = ~(np.abs(bt - at) <= TOLERANCE).all(axis=2)
    for r, c in zip(*np.nonzero(bad)):
        y, x = r * TILE, c * TILE
        diff[y : y + TILE, x : x + TILE] = (0.5 * diff[y : y + TILE, x : x + TILE] + 0.5 * np.array([255, 0, 0])).astype("uint8")
    img = Image.fromarray(diff)
    draw = ImageDraw.Draw(img)
    for card in missed:
        draw.rectangle([card["x"], card["y"], card["x"] + card["w"], card["y"] + card["h"]], outline=(255, 0, 0), width=3)
    for card in extra:
        draw.rectangle([card["x"], card["y"], card["x"] + card["w"], card["y"] + card["h"]], outline=(0, 0, 255), width=3)
    img.save(Path(shot_dir) / f"{name}.diff.png")


# ---------------------------------------------------------------- run

def parse_region(text):
    allowed = " and ".join(",".join(map(str, r)) for r in ALLOWED_REGIONS)
    try:
        region = tuple(int(p) for p in text.split(","))
    except ValueError:
        raise UsageError(f"bad --region {text!r}: want x,y,w,h; the only regions accepted are {allowed}")
    if region not in ALLOWED_REGIONS:
        raise UsageError(f"--region is accepted only for {allowed} (the shell check), not {text}")
    return region


def run(name, shot_dir, regions=(), design=DESIGN, out=print):
    """Print the lines and return the exit code."""
    if name not in SCREENS:
        raise UsageError(f"unknown screen {name!r}; the {len(SCREENS)} names are: {', '.join(SCREENS)}")
    bad = check_manifest(design)
    if bad:
        raise UsageError("board files differ from MANIFEST.sha256: " + ", ".join(bad))
    if regions and name != SHELL_BOARD:
        raise UsageError(f"--region is only for the shell check on {SHELL_BOARD}, not {name}: a screen is judged by the whole run (whole, cards)")
    board, app, rects, app_cards = load_pictures(name, shot_dir, design)
    if regions:
        scores = []
        for region in regions:
            score = whole_score(board, app, region)
            scores.append(score)
            out(f"{name} region={','.join(map(str, region))} whole={score:.3f}")
        ok = all(s >= PASS_LIMIT for s in scores)
        # a different verdict word: a region run is never a screen's PASS
        out(f"{name} shell {'PASS' if ok else 'FAIL'}")
        return 0 if ok else 1
    whole = whole_score(board, app)
    cards = board_cards(rects)
    matched, missed, extra = match_cards(cards, app_cards)
    count_ok = len(app_cards) == len(cards)
    lowest, label = ink_score(board, app, cards)
    out(f"{name} whole={whole:.3f}")
    out(f"{name} cards matched={matched}/{len(cards)}")
    if not count_ok:
        out(f"{name} app drew {len(app_cards)} cards, the board has {len(cards)}")
    out(f"{name} ink={lowest:.3f} ({label})")
    write_pictures(name, shot_dir, board, app, missed, extra)
    ok = whole >= PASS_LIMIT and matched == len(cards) and count_ok
    out(f"{name} {'PASS' if ok else 'FAIL'}")
    return 0 if ok else 1


class _Parser(argparse.ArgumentParser):
    """Argument mistakes are usage errors of this tool (exit 2) that say what is accepted."""

    def error(self, message):
        allowed = " and ".join(",".join(map(str, r)) for r in ALLOWED_REGIONS)
        raise UsageError(f"{message} (usage: NAME DIR [--region=x,y,w,h]; the only regions accepted are {allowed})")


def main(argv=None):
    ap = _Parser(description="Compare a screen of the usage app with its design board.")
    ap.add_argument("name", nargs="?")
    ap.add_argument("dir", nargs="?")
    ap.add_argument("--region", action="append", default=[], help="x,y,w,h; only the two shell regions")
    ap.add_argument("--check-manifest", action="store_true", help="verify the sha256 of the board files")
    ap.add_argument("--check-src", action="store_true", help="fail if the app source mentions the board folder")
    try:
        args = ap.parse_args(argv)
        if args.check_manifest:
            bad = check_manifest()
            for b in bad:
                print(f"differs: {b}")
            print("manifest OK" if not bad else "manifest FAIL")
            return 1 if bad else 0
        if args.check_src:
            hits = check_no_board_read()
            for h in hits:
                print(f"reads the board folder: {h}")
            print("no board read OK" if not hits else "no board read FAIL")
            return 1 if hits else 0
        if not args.name or not args.dir:
            ap.error("NAME and DIR are required")
        regions = [parse_region(r) for r in args.region]
        return run(args.name, args.dir, regions)
    except UsageError as e:
        print(f"error: {e}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
