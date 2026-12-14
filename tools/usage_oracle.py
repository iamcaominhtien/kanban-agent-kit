#!/usr/bin/env python3
"""Independent oracle for the usage data layer (KAK-17). Written without reading the Rust code.

Usage: usage_oracle.py TRANSCRIPT.jsonl [...]      prints one JSON object per file
Per file: tokens per model counted once per message id over the whole file (a set), compactions, cost (last cost-state of the file's own
session minus the last one of an inherited prefix), lines, session id. Reads only; prints no text.
"""
import json
import os
import sys


def oracle(path):
    # A main transcript is named after its own session; a fork or resume starts with the parent's
    # records, so the first record's sessionId is not the file's own.
    is_main = os.path.basename(os.path.dirname(path)) != "subagents"
    sid = os.path.splitext(os.path.basename(path))[0] if is_main else None
    seen = set()
    models = {}
    cost = inherited = None
    compactions = 0
    tool_calls = 0
    for raw in open(path, "rb"):
        try:
            o = json.loads(raw)
        except Exception:
            continue
        t = o.get("type")
        if sid is None and o.get("sessionId") and t != "cost-state":
            sid = o["sessionId"]
        # records of another session at the top of a main transcript are the parent's history (a
        # fork or resume copies it): not this session's tokens, tools or compactions; only its cost
        # record is read, to be subtracted
        if is_main and o.get("sessionId") and o["sessionId"] != sid and t != "cost-state":
            continue
        if t == "assistant":
            m = o.get("message") or {}
            for b in m.get("content") or []:
                if isinstance(b, dict) and b.get("type") == "tool_use":
                    tool_calls += 1
            i = m.get("id")
            if i and i in seen:
                continue
            if i:
                seen.add(i)
            u = m.get("usage")
            if not u:
                continue
            d = models.setdefault(m.get("model", "unknown"), dict(input=0, output=0, cache_read=0, cache_write=0, messages=0))
            d["input"] += u.get("input_tokens", 0)
            d["output"] += u.get("output_tokens", 0)
            d["cache_read"] += u.get("cache_read_input_tokens", 0)
            d["cache_write"] += u.get("cache_creation_input_tokens", 0)
            d["messages"] += 1
        elif t == "system" and o.get("subtype") == "compact_boundary":
            compactions += 1
        elif t == "cost-state":
            if sid is None or o.get("sessionId") == sid:
                cost = o
            else:
                inherited = o
    own = None
    if cost is not None:
        own = max(cost["totalCostUSD"] - (inherited["totalCostUSD"] if inherited else 0.0), 0.0)
    return dict(file=path, session_id=sid, models=models, compactions=compactions, tool_calls=tool_calls,
                cost_usd=own,
                lines_added=cost.get("totalLinesAdded") if cost else None,
                lines_removed=cost.get("totalLinesRemoved") if cost else None)


if __name__ == "__main__":
    for p in sys.argv[1:]:
        print(json.dumps(oracle(p)))
