#!/usr/bin/env python3
"""Build the fixture HOME for kit-usage tests from real transcripts (KAK-17, AC 13).

Usage: build_fixture_home.py OUT_DIR SHAPE=SOURCE.jsonl [SHAPE=SOURCE.jsonl ...]
Each source is sanitised by make_fixtures.py (text, paths and ids replaced; numbers, models, tool names and times
kept) into OUT_DIR/.claude/projects/-fixture-<shape>/<fake id>.jsonl, subagent files go next to it with a
meta.json holding only the agent type. expected.json gets the oracle's numbers computed on the ORIGINAL source;
the script stops if the sanitised copy gives different numbers.
"""
import glob, json, os, subprocess, sys

here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, here)
import make_fixtures as mf  # noqa: E402
import usage_oracle as uo  # noqa: E402



def transform(path, shape):
    """Synthetic shapes made from a real, sanitised file (documented in tests/fixtures/README.md)."""
    lines = [json.loads(l) for l in open(path)]
    if shape == "oldver":
        # An old Claude Code: no effort, no lines in cost-state, no cache split, an older version string.
        for o in lines:
            o.pop("effort", None)
            o["version"] = "2.0.10" if "version" in o else o.get("version")
            if o.get("type") == "cost-state":
                o.pop("totalLinesAdded", None)
                o.pop("totalLinesRemoved", None)
            u = (o.get("message") or {}).get("usage")
            if isinstance(u, dict):
                u.pop("cache_creation", None)
        lines = [{k: v for k, v in o.items() if v is not None} for o in lines]
    if shape == "running":
        # Written so far: the first 60 % of the records, no cost-state yet, a last line cut in half.
        lines = [o for o in lines if o.get("type") != "cost-state"]
        lines = lines[: max(3, int(len(lines) * 0.6))]
    body = "\n".join(json.dumps(o, separators=(",", ":")) for o in lines) + "\n"
    if shape == "running":
        body += '{"type":"assistant","sessionId":"cut","message":{"id":"half"'  # no newline: still being written
    open(path, "w").write(body)


out = sys.argv[1]
expected = {}
for spec in sys.argv[2:]:
    shape, src = spec.split("=", 1)
    cwd = f"/fixture/{shape}" if shape != "sandbox" else "/private/tmp/fixture-sandbox"
    proj = os.path.join(out, ".claude/projects", "-fixture-" + shape)
    os.makedirs(proj, exist_ok=True)
    salt = mf.hashlib.sha256(src.encode()).hexdigest()[:8]
    sid = mf.uuidish(mf.fake(os.path.basename(src)[:-6], salt))
    dst = os.path.join(proj, sid + ".jsonl")
    subprocess.run([sys.executable, os.path.join(here, "make_fixtures.py"), src, dst, "--cwd", cwd], check=True, capture_output=True)
    synthetic = shape in ("oldver", "running")
    if synthetic:
        transform(dst, shape)
    a, b = (uo.oracle(dst), uo.oracle(dst)) if synthetic else (uo.oracle(src), uo.oracle(dst))
    for k in ("models", "compactions", "tool_calls", "cost_usd", "lines_added", "lines_removed"):
        if a[k] != b[k]:
            sys.exit(f"{shape}: sanitised copy differs on {k}: {a[k]} vs {b[k]}")
    subdir = src[:-6] + "/subagents"
    if os.path.isdir(subdir):
        os.makedirs(os.path.join(proj, sid, "subagents"), exist_ok=True)
        for sf in sorted(glob.glob(subdir + "/agent-*.jsonl"))[:6]:
            name = os.path.basename(sf)
            subprocess.run([sys.executable, os.path.join(here, "make_fixtures.py"), sf, os.path.join(proj, sid, "subagents", name), "--cwd", cwd], check=True, capture_output=True)
            meta = sf[:-6] + ".meta.json"
            at = None
            if os.path.exists(meta):
                at = json.load(open(meta)).get("agentType")
            json.dump({"agentType": at or "general-purpose"}, open(os.path.join(proj, sid, "subagents", name[:-6] + ".meta.json"), "w"))
    expected[b["session_id"]] = dict(shape=shape, models=b["models"], compactions=b["compactions"], tool_calls=b["tool_calls"],
                         cost_usd=b["cost_usd"], lines_added=b["lines_added"], lines_removed=b["lines_removed"])
json.dump(expected, open(os.path.join(out, "expected.json"), "w"), indent=1, sort_keys=True)
print("fixtures:", len(expected))
