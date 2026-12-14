#!/usr/bin/env python3
"""Turn real Claude Code transcripts into safe test fixtures (KAK-17).

Usage: make_fixtures.py SOURCE.jsonl OUT.jsonl [--cwd /fixture/path] [--keep-last-lines N]

A WHITELIST is applied: only the structural fields the data layer reads survive. Every text, tool
input, tool result, title, prompt and path is dropped or replaced, and every id is remapped to a
stable fake. Unknown record types are dropped. Numbers (tokens, cost, durations) and model names,
tool names, timestamps, versions and efforts are real.
"""
import hashlib
import json
import sys

KEEP_TOP = {"type", "subtype", "timestamp", "version", "effort", "isSidechain", "thinkingDurationMs",
            "hookCount", "hookErrors", "failedHookErrorIndexes", "level", "isCompactSummary"}
KEEP_COST = {"type", "totalCostUSD", "totalAPIDuration", "totalToolDuration", "totalLinesAdded",
             "totalLinesRemoved", "totalDuration", "startTime", "hasUnknownModelCost", "modelUsage"}
KEEP_RECORDS = {"assistant", "user", "system", "cost-state", "attachment"}
ID_KEYS = {"sessionId", "uuid", "parentUuid", "requestId"}


def fake(v, salt):
    return hashlib.sha256((salt + str(v)).encode()).hexdigest()[:32]


def uuidish(h):
    return f"{h[:8]}-{h[8:12]}-{h[12:16]}-{h[16:20]}-{h[20:32]}"


def clean_content(c):
    if isinstance(c, str):
        return "x"
    out = []
    for b in c or []:
        if not isinstance(b, dict):
            continue
        t = b.get("type")
        if t == "tool_use":
            out.append({"type": "tool_use", "name": b.get("name", "tool"), "id": uuidish(fake(b.get("id"), "t")), "input": {}})
        elif t == "tool_result":
            out.append({"type": "tool_result", "tool_use_id": uuidish(fake(b.get("tool_use_id"), "t")), "content": "x",
                        **({"is_error": True} if b.get("is_error") else {})})
        elif t == "thinking":
            out.append({"type": "thinking", "thinking": "x"})
        else:
            out.append({"type": "text", "text": "x"})
    return out


def clean(o, salt, cwd):
    t = o.get("type")
    if t not in KEEP_RECORDS:
        return None
    if t == "cost-state":
        r = {k: v for k, v in o.items() if k in KEEP_COST}
        r["sessionId"] = uuidish(fake(o.get("sessionId"), salt))
        return r
    r = {k: v for k, v in o.items() if k in KEEP_TOP}
    for k in ID_KEYS:
        if o.get(k):
            r[k] = uuidish(fake(o[k], salt))
    if o.get("cwd"):
        r["cwd"] = cwd
    if o.get("gitBranch"):
        r["gitBranch"] = "main"
    if t == "system" and isinstance(o.get("hookInfos"), list):
        r["hookInfos"] = []
    if t in ("assistant", "user"):
        m = o.get("message") or {}
        mm = {"role": m.get("role"), "content": clean_content(m.get("content"))}
        if t == "assistant":
            mm["id"] = "msg_" + fake(m.get("id"), "m")[:20]
            mm["model"] = m.get("model")
            u = m.get("usage")
            if isinstance(u, dict):
                mm["usage"] = {k: v for k, v in u.items() if k in (
                    "input_tokens", "output_tokens", "cache_read_input_tokens", "cache_creation_input_tokens",
                    "cache_creation", "output_tokens_details")}
        r["message"] = mm
    return r


def main():
    a = sys.argv[1:]
    src, dst = a[0], a[1]
    cwd = a[a.index("--cwd") + 1] if "--cwd" in a else "/fixture/project"
    keep_last = int(a[a.index("--keep-last-lines") + 1]) if "--keep-last-lines" in a else None
    salt = hashlib.sha256(src.encode()).hexdigest()[:8]
    lines = []
    for raw in open(src, "rb"):
        try:
            o = json.loads(raw)
        except Exception:
            continue
        c = clean(o, salt, cwd)
        if c is not None:
            lines.append(json.dumps(c, separators=(",", ":")))
    if keep_last:
        lines = lines[:keep_last]
    open(dst, "w").write("\n".join(lines) + "\n")
    print(f"{dst}: {len(lines)} records")


if __name__ == "__main__":
    main()
