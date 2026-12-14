#!/usr/bin/env python3
"""Compare `kanban-kit usage sessions` with tools/usage_oracle.py on real, finished transcripts.

Usage: usage_compare.py KANBAN_KIT_BINARY [N] [SEED]
Picks N (default 40) transcripts not modified in the last 2 hours from ~/.claude/projects, hard-links them
into a temp folder (nothing under ~/.claude is written) and checks tokens, cost and compactions.
"""
import glob, json, os, random, shutil, subprocess, sys, tempfile, time

here = os.path.dirname(os.path.abspath(__file__))
binary = sys.argv[1]
n = int(sys.argv[2]) if len(sys.argv) > 2 else 40
seed = int(sys.argv[3]) if len(sys.argv) > 3 else 7
src = os.path.expanduser("~/.claude/projects")
dst = tempfile.mkdtemp(prefix="usage-compare-")
files = [f for f in glob.glob(src + "/*/*.jsonl") if time.time() - os.stat(f).st_mtime > 7200 and os.stat(f).st_size > 20000]
random.seed(seed)
samp = random.sample(files, min(n, len(files)))
for f in samp:
    d = os.path.join(dst, os.path.basename(os.path.dirname(f)))
    os.makedirs(d, exist_ok=True)
    try:
        os.link(f, os.path.join(d, os.path.basename(f)))
    except OSError:
        shutil.copy(f, d)
r = subprocess.run([binary, "usage", "--no-index", "--include-sandbox", "--json", "sessions", "--projects", dst], capture_output=True, text=True)
by = {x["session_id"]: x for x in json.loads(r.stdout)["sessions"]}
ok = bad = 0
for f in samp:
    o = json.loads(subprocess.run([sys.executable, os.path.join(here, "usage_oracle.py"), f], capture_output=True, text=True).stdout)
    x = by.get(o["session_id"])
    if not x:
        print("missing", o["session_id"]); bad += 1; continue
    t = x["tokens_main"]
    mine = (t["input"], t["output"], t["cache_read"], (t["cache_write_5m"] or 0) + (t["cache_write_1h"] or 0) + t["cache_write_unsplit"])
    om = tuple(sum(m[k] for m in o["models"].values()) for k in ("input", "output", "cache_read", "cache_write"))
    cost_ok = (o["cost_usd"] is None and x["cost"]["source"] != "cost-state") or (
        o["cost_usd"] is not None and abs(o["cost_usd"] - (x["cost"]["usd"] if x["cost"]["usd"] is not None else -1)) < 1e-9)
    if mine == om and cost_ok and x["compactions"] == o["compactions"]:
        ok += 1
    else:
        bad += 1; print("DIFF", o["session_id"], mine, om, o["cost_usd"], x["cost"])
print(f"sampled {len(samp)} ok {ok} bad {bad}")
shutil.rmtree(dst, ignore_errors=True)
sys.exit(1 if bad else 0)
