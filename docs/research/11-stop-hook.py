#!/usr/bin/env python3
"""KAK-9: a Stop hook that catches "permission to finish its own work" (proposal, measured offline).

As a hook (settings: hooks.Stop -> command `python3 11-stop-hook.py`): reads the Stop event on
stdin, looks at `last_assistant_message`, and when it ends by asking the user whether to do,
fix, finish or continue in-scope work it prints {"decision":"block","reason":...} so Claude
keeps working. It never blocks twice in a row (`stop_hook_active`), and never blocks a question
about an outward or hard-to-undo action (commit, push, PR, merge, delete, send, spend).

Offline measurement (reads ~/.claude/projects, writes nothing):
    11-stop-hook.py --eval [--sample N]
"""
import glob, json, os, random, re, sys

ASK = re.compile(
    r"(want me to|should i\b|shall i\b|do you want|would you like|or (move|go|fix|ship|leave|later)|"
    r"now or later|bạn muốn|có nên|làm tiếp hay|hay là|muốn (tôi|mình)|có muốn|anh muốn|"
    r"hay (để|chuyển|sửa|bỏ|làm)|để sau không|ngay không|bạn đồng ý không)", re.I)
OUTWARD = re.compile(
    r"(commit|push|\bpr\b|pull request|mở pr|merge|squash|delete|x[oó][áa]|remove the branch|\bsend\b|gửi|"
    r"\$\s?\d|chi phí|spend|release|deploy|publish|đăng|force|tag\b|gia hạn)", re.I)
GAP = re.compile(r"(^|\n)\W*(not done|chưa làm|chưa xong|còn thiếu|left out|skipped|chưa kiểm|còn lại)", re.I)
SIZE = re.compile(r"\b(large|big|complex|weeks?|months?|days?|tốn công|lớn hơn|phức tạp|mất thời gian)\b", re.I)
DEFER = re.compile(r"(for now|later|to a separate|separate ticket|not this round|để sau|tách ticket|chưa làm|bỏ)", re.I)

REASON = (
    "Your last message asks the user whether to do work that is already part of the task. "
    "Do that work now, then report what you did. Keep a question only if it is about an action "
    "that is hard to undo or outside this machine, a real choice between approaches with different "
    "visible results, or a fact only the user has; say which one it is."
)


def detect(text):
    """Return the list of reasons this closing message looks like unnecessary asking."""
    if not text:
        return []
    tail = text.strip()[-350:]
    reasons = []
    asks = "?" in tail and ASK.search(tail) is not None
    outward = OUTWARD.search(tail) is not None
    if asks and not outward:
        reasons.append("asks_to_continue")
        if GAP.search(text[-1500:]):
            reasons.append("gap_list_then_question")
    if SIZE.search(text[-800:]) and DEFER.search(text[-800:]) and "?" in tail:
        reasons.append("size_excuse_then_question")
    return reasons


def hook():
    ev = json.load(sys.stdin)
    if ev.get("stop_hook_active"):
        return 0
    if detect(ev.get("last_assistant_message", "")):
        print(json.dumps({"decision": "block", "reason": REASON}))
    return 0


def final_turns():
    root = os.path.expanduser("~/.claude/projects")
    seen = set()
    for f in glob.glob(root + "/*/*.jsonl"):
        cur = None
        for l in open(f, errors="replace"):
            if not l.startswith("{"):
                continue
            try:
                m = json.loads(l)
            except ValueError:
                continue
            if m.get("isSidechain"):
                continue
            t = m.get("type")
            if t == "user" and not m.get("isMeta"):
                c = m.get("message", {}).get("content")
                if isinstance(c, list) and any(isinstance(b, dict) and b.get("type") == "tool_result" for b in c):
                    continue
                if cur:
                    k = (cur[:200], cur[-200:])
                    if k not in seen:
                        seen.add(k)
                        yield cur
                cur = None
            elif t == "assistant":
                c = m.get("message", {}).get("content")
                if isinstance(c, list):
                    for b in c:
                        if isinstance(b, dict) and b.get("type") == "text" and b.get("text", "").strip():
                            cur = b["text"]
        if cur:
            k = (cur[:200], cur[-200:])
            if k not in seen:
                seen.add(k)
                yield cur


def evaluate(sample):
    turns = list(final_turns())
    hits = {}
    for t in turns:
        r = tuple(detect(t))
        if r:
            hits.setdefault(r, []).append(t)
    print(f"unique final turns: {len(turns)}")
    for r, v in sorted(hits.items(), key=lambda x: -len(x[1])):
        print(f"  {','.join(r):55} {len(v)} ({100 * len(v) / len(turns):.1f}%)")
    allhits = [t for v in hits.values() for t in v]
    print(f"blocked in total: {len(allhits)} ({100 * len(allhits) / len(turns):.1f}%)")
    random.seed(9)
    for i, t in enumerate(random.sample(allhits, min(sample, len(allhits)))):
        print(f"\n--- sample {i}\n...{t.strip()[-330:]}")


if __name__ == "__main__":
    if "--eval" in sys.argv:
        n = int(sys.argv[sys.argv.index("--sample") + 1]) if "--sample" in sys.argv else 30
        evaluate(n)
    else:
        sys.exit(hook())
