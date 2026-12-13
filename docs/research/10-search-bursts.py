#!/usr/bin/env python3
"""How often does the main agent read or search in a long unbroken run (Read / Grep / Glob)
and how much result text does such a run put into the main context?

Read-only on the Claude Code transcripts (~/.claude/projects/**/*.jsonl, subagent files
skipped). Prints counts and character totals only, never any transcript text.
Tokens are estimated as characters / 4 (an estimate, not a measurement).

A run is a maximal sequence of main-agent tool calls that are all Read, Grep or Glob
(with --bash, also Bash commands that start with grep, rg, find, cat, sed, head, tail, ls, wc, awk, fd),
with no other tool call and no user-typed message between them.
"""
import glob
import json
import os
import sys
from collections import Counter

SEARCH = {"Read", "Grep", "Glob"}
# Bash commands that only read or search (the first word of the command line)
READ_WORDS = {"grep", "rg", "find", "cat", "sed", "head", "tail", "ls", "wc", "awk", "fd"}
WITH_BASH = "--bash" in sys.argv


def is_search(b):
    if b.get("name") in SEARCH:
        return True
    if WITH_BASH and b.get("name") == "Bash":
        cmd = (b.get("input") or {}).get("command", "").strip().split()
        return bool(cmd) and cmd[0] in READ_WORDS
    return False


def result_chars(content):
    if isinstance(content, str):
        return len(content)
    if isinstance(content, list):
        return sum(len(b.get("text", "")) for b in content if isinstance(b, dict))
    return 0


def main():
    root = os.path.expanduser("~/.claude/projects")
    files = [f for f in glob.glob(root + "/**/*.jsonl", recursive=True) if "/subagents/" not in f]
    runs = []  # (length, chars)
    all_chars = 0
    all_calls = 0
    for f in files:
        cur = None  # [length, chars, ids]
        owner = {}  # tool_use_id -> run list
        try:
            fh = open(f, errors="replace")
        except OSError:
            continue
        for line in fh:
            if '"tool_use"' not in line and '"tool_result"' not in line and '"type":"user"' not in line:
                continue
            try:
                e = json.loads(line)
            except ValueError:
                continue
            if e.get("isSidechain"):
                continue
            t = e.get("type")
            msg = e.get("message") or {}
            content = msg.get("content")
            if t == "assistant" and isinstance(content, list):
                for b in content:
                    if not isinstance(b, dict) or b.get("type") != "tool_use":
                        continue
                    all_calls += 1
                    if is_search(b):
                        if cur is None:
                            cur = [0, 0]
                            runs.append(cur)
                        cur[0] += 1
                        owner[b["id"]] = cur
                    else:
                        cur = None
            elif t == "user":
                if isinstance(content, list) and any(
                    isinstance(b, dict) and b.get("type") == "tool_result" for b in content
                ):
                    for b in content:
                        if isinstance(b, dict) and b.get("type") == "tool_result":
                            n = result_chars(b.get("content"))
                            all_chars += n
                            r = owner.get(b.get("tool_use_id"))
                            if r is not None:
                                r[1] += n
                else:
                    cur = None  # a message typed by the user
        fh.close()
    print(f"transcripts {len(files)}, main-agent tool calls {all_calls}, search runs {len(runs)}")
    print(f"all main-agent tool-result chars {all_chars} (about {all_chars // 4} tokens)")
    dist = Counter()
    for n, _ in runs:
        dist[min(n, 30)] += 1
    print("run length -> count (30 means 30 or more)")
    for k in sorted(dist):
        print(f"  {k:>2}: {dist[k]}")
    for lo in (1, 3, 5, 10, 20):
        sel = [(n, c) for n, c in runs if n >= lo]
        ch = sum(c for _, c in sel)
        print(
            f"runs with >= {lo:>2} calls: {len(sel):>5}, result tokens about {ch // 4:>9}"
            f" ({100 * ch / max(all_chars, 1):.1f}% of all main-agent tool results)"
        )
    if runs:
        big = sorted((c for _, c in runs if True), reverse=True)
        med = sorted(c for n, c in runs if n >= 5)
        if med:
            print(
                f"for runs of >= 5 calls: median {med[len(med) // 2] // 4} tokens, "
                f"p90 {med[int(len(med) * 0.9)] // 4} tokens"
            )


main()
