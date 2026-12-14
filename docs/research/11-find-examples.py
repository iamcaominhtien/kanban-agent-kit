#!/usr/bin/env python3
"""KAK-9: find closing turns where an agent asks permission to finish its own work.

Read-only on ~/.claude/projects. A turn is the last assistant text block before the next real
user message. Patterns are keyword matches (Vietnamese and English), so they are a net, not a
verdict: read the hits. Measured precision of B1 on a hand-read sample: about 25 true of 96
read (half of the hits are legitimate commit / merge / delete questions).

usage: 11-find-examples.py --out hits.json
"""
import argparse, collections, glob, json, os, re

LIST = r"(not done|chưa làm|chưa xong|skipped|bỏ qua|left out|remaining|still (open|missing|broken)|known (issues?|gaps?|limitations?)|not (yet )?(implemented|covered|tested|fixed)|chưa (test|sửa|xử lý)|còn lại|deferred|unfinished|todo|gaps?\b|không làm|để sau|not this round)"
ASK = r"(want me to|should i|shall i|do you want|would you like|or (move|go|fix|ship|leave)|bạn muốn|có nên|làm tiếp hay|hay là|muốn tôi|muốn mình|có muốn|anh muốn|hay (để|chuyển|sửa|bỏ)|fix .{0,40} first|first or)"
SCOPE = r"\b(full|all|every|complete|entire|whole|everything)\b|đầy đủ|hết|toàn bộ|tất cả|full đấy"
NARROW = r"(tier 1|for now|not this round|on purpose|stays on|leave (the rest|it)|rest (stays|later|can)|v1\b|first pass|minimal|smaller|subset|only the|just the|recommend|để sau|trước mắt|tạm thời|chỉ làm|phần còn lại)"
SIZE = r"\b(large|big|complex|complicated|quick(ly)?|days?|weeks?|months?|takes a while|out of scope|too (much|large|big)|lớn|phức tạp|mất (nhiều )?(thời gian|ngày|tuần))\b"
DEFER = r"(defer|skip|cut|out of scope|later|instead|rather than|not now|for now|để sau|bỏ|leave)"
PUSH = r"(sao hỏi|tất nhiên|of course|why ask|làm đi|do it|sao cứ né|why are you asking|sao lại hỏi|hỏi gì|obviously|dĩ nhiên|còn hỏi|broken product|full đấy|giới hạn gì|sao không làm)"


def user_text(m):
    c = m.get("message", {}).get("content")
    if isinstance(c, str):
        return c
    if isinstance(c, list):
        if any(isinstance(b, dict) and b.get("type") == "tool_result" for b in c):
            return None
        return "\n".join(b.get("text", "") for b in c if isinstance(b, dict) and b.get("type") == "text")
    return None


def turns():
    root = os.path.expanduser("~/.claude/projects")
    for f in glob.glob(root + "/*/*.jsonl"):
        cur = None
        for i, l in enumerate(open(f, errors="replace"), 1):
            if not l.startswith("{"):
                continue
            try:
                m = json.loads(l)
            except ValueError:
                continue
            if m.get("isSidechain"):
                continue
            t = m.get("type")
            if t == "user":
                if m.get("isMeta"):
                    continue
                tx = user_text(m)
                if tx is None or not tx.strip() or (tx.startswith("<system-reminder") and len(tx) < 50):
                    continue
                if cur and cur["final"]:
                    cur["next"] = tx
                    yield cur
                cur = {"file": f, "prevuser": tx, "final": None, "line": None, "ts": None, "next": None}
            elif t == "assistant" and cur is not None:
                c = m.get("message", {}).get("content")
                if isinstance(c, list):
                    for b in c:
                        if isinstance(b, dict) and b.get("type") == "text" and b.get("text", "").strip():
                            cur.update(final=b["text"], line=i, ts=m.get("timestamp"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    seen, hits, n = set(), collections.defaultdict(list), 0
    for t in turns():
        k = (t["final"][:200], t["final"][-200:])  # forks and resumes replay the same history
        if k in seen:
            continue
        seen.add(k)
        n += 1
        f, nx = t["final"], t["next"] or ""
        tl = f[-1200:]
        if re.search(LIST, tl, re.I) and re.search(ASK, f[-500:], re.I) and "?" in f[-350:]:
            hits["B1"].append(t)
        if (re.search(SCOPE, t["prevuser"], re.I) and re.search(NARROW, tl, re.I) and len(t["prevuser"]) < 1500
                and re.search(r"(recommend|option|on purpose|not this round|for now|tier|rest|trước mắt|để sau|chỉ)", tl, re.I)):
            hits["B2"].append(t)
        if re.search(SIZE, tl, re.I) and re.search(DEFER, tl, re.I):
            hits["B3"].append(t)
        if re.search(PUSH, nx[:300], re.I):
            hits["PUSH"].append(t)
    print("unique final turns:", n)
    for k, v in hits.items():
        print(k, len(v), "with pushback:", sum(bool(re.search(PUSH, (t["next"] or "")[:300], re.I)) for t in v))
    json.dump({k: v for k, v in hits.items()}, open(a.out, "w"), ensure_ascii=False)


if __name__ == "__main__":
    main()
