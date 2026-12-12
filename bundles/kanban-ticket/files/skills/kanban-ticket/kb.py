#!/usr/bin/env python3
"""Work a Kanban board ticket through the board's REST API with short output.

Usage: python3 -I kb.py COMMAND ... (see SKILL.md). Standard library only.
The board listens on 127.0.0.1 only; the port is KANBAN_PORT, else the one saved in
~/.kanban-board/config.json (KANBAN_CONFIG_DIR picks another folder)."""
import http.client
import json
import os
import re
import socket
import sys
import urllib.error
import urllib.parse
import urllib.request

AUTHOR = (os.environ.get("KB_AUTHOR") or "").strip() or "Claude"
STATUSES = ("backlog", "todo", "in-progress", "review", "testing", "done", "wont_do")
KINDS = ("investigation", "fix_attempt", "root_cause", "blocked", "resolved")
ROLES = ("PM", "Developer", "BA", "Tester", "Designer", "Other")
PARTS = ("head", "desc", "ac", "tasks", "tests", "comments", "log")
TIMEOUT = min(60.0, max(0.5, float(os.environ.get("KB_TIMEOUT", "15") or 15)))  # seconds; the env var is for tests
# Longest text the board takes for each kind of entry (its MCP tool documents the same limits).
LIMITS = {"log": 20000, "comment": 50000, "ac": 1000, "task": 500, "test title": 300}
USAGE = """usage: kb.py COMMAND ...
  show KEY [--only desc,ac,tasks,tests,comments,log]
  start KEY | finish KEY | status KEY STATUS
  log KEY TEXT [--kind K] [--role R] | comment KEY TEXT
  ac-add KEY TEXT | ac KEY N done|open | task-add KEY TEXT | task KEY N done|open
  test-add KEY TITLE [--steps S] [--expected E] | test-run KEY TC-n pass|fail [--proof P] [--role executor|tester]"""


class Fail(Exception):
    def __init__(self, msg, code=2):
        Exception.__init__(self, msg)
        self.code = code


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a, **k):
        return None


# No proxy (the board is on this machine) and no redirects (nothing may send us elsewhere).
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect)


def valid_port(v):
    return isinstance(v, int) and not isinstance(v, bool) and 1 <= v <= 65535


def port():
    env = os.environ.get("KANBAN_PORT", "").strip()
    if env:
        if env.isdigit() and valid_port(int(env)):
            return int(env)
        raise Fail("KANBAN_PORT=%r is not a port number (1-65535)" % env[:40])
    d = os.environ.get("KANBAN_CONFIG_DIR") or os.path.join(os.path.expanduser("~"), ".kanban-board")
    where = os.path.join(d, "config.json")
    try:
        with open(where) as f:
            p = json.load(f)["port"]
    except (OSError, ValueError, KeyError, TypeError):
        raise Fail("cannot read the board's port from %s: start the board app once, or set KANBAN_PORT" % where)
    if not valid_port(p):
        raise Fail("the port in %s is not usable (%r): set KANBAN_PORT" % (where, p))
    return p


def call(method, path, body=None, want_object=False):
    p = port()
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request("http://127.0.0.1:%d%s" % (p, path), data=data, method=method,
                                 headers={"Content-Type": "application/json"})
    try:
        with OPENER.open(req, timeout=TIMEOUT) as r:
            raw = r.read()
    except urllib.error.HTTPError as e:
        if 300 <= e.code < 400:
            raise Fail("the board answered with a redirect; refusing to follow it", 1)
        detail = e.read(300).decode("utf-8", "replace")
        if e.code == 404:
            raise Fail("not found: %s %s" % (method, path))
        raise Fail("the board refused (%d): %s" % (e.code, " ".join(detail.split())[:200]), 1)
    except urllib.error.URLError as e:
        if isinstance(e.reason, ConnectionRefusedError):
            raise Fail("the Kanban board app is not running (nothing answers on 127.0.0.1:%d). Open the app, or use the kanban MCP tools" % p)
        if isinstance(e.reason, (socket.timeout, TimeoutError)):
            raise Fail("the board did not answer within %g s" % TIMEOUT, 1)
        raise Fail("cannot reach the board on 127.0.0.1:%d: %s" % (p, e.reason), 1)
    except (socket.timeout, TimeoutError):
        raise Fail("the board did not answer within %g s" % TIMEOUT, 1)
    except (OSError, http.client.HTTPException) as e:
        raise Fail("the board closed the connection or sent a broken answer: %s" % type(e).__name__, 1)
    if not raw.strip():
        if want_object:
            raise Fail("the board sent an empty answer", 1)
        return None
    try:
        out = json.loads(raw)
    except ValueError:
        raise Fail("the board sent something that is not JSON: %s" % " ".join(raw[:80].decode("utf-8", "replace").split()), 1)
    if want_object and not isinstance(out, dict):
        raise Fail("the board sent something that is not a ticket", 1)
    return out


KEY = re.compile(r"[A-Za-z][A-Za-z0-9]*-[0-9]+")


def key_of(raw):
    """A ticket key such as KAK-6; anything else never reaches the URL."""
    if not KEY.fullmatch(raw or ""):
        raise Fail("%r is not a ticket key (expected something like KAK-6)" % (raw or "")[:60])
    return raw.upper()


def ticket(key):
    return call("GET", "/tickets/" + key, want_object=True)


def text_ok(text, what):
    if not text or not text.strip():
        raise Fail("the %s text is empty" % what)
    if len(text) > LIMITS[what]:
        raise Fail("the %s text is %d characters; the board takes at most %d" % (what, len(text), LIMITS[what]))
    return text


def clean(s):
    """One line of printable text: control characters (colour codes, CR, tabs) never reach the model."""
    s = " ".join(str(s if s is not None else "").split())
    return "".join(ch if ch.isprintable() else "?" for ch in s)


def cut(text, n):
    text = clean(text)
    return text if len(text) <= n else text[: n - 1] + "…"


def nth(items, n, what):
    if not (n.isdigit() and 1 <= int(n) <= len(items)):
        raise Fail("%s %r does not exist: use a whole number from 1 to %d (`show` prints the numbers)" % (what, n[:20], len(items)))
    return items[int(n) - 1]


def header(t):
    return "%s [%s] %s: %s" % (t.get("id", "?"), clean(t.get("status")), clean(t.get("priority")) or "-", cut(t.get("title"), 120))


def mark(a):
    return "x" if a.get("done") else " "


def view(t, only):
    out = []
    parts = only or ["head", "ac", "tasks", "testsum"]
    if "head" in parts:
        out.append(header(t))
    if "desc" in parts:
        desc = (t.get("description") or "").strip()
        if desc:
            out.extend("".join(c if c.isprintable() else "?" for c in line) for line in desc.splitlines())
        else:
            out.append("(no description)")
    if "ac" in parts:
        for i, a in enumerate(t.get("acceptance_criteria") or [], 1):
            out.append("ac %d [%s] %s" % (i, mark(a), cut(a.get("text"), 140)))
    if "tasks" in parts:
        for i, a in enumerate(t.get("sub_tasks") or [], 1):
            out.append("task %d [%s] %s" % (i, mark(a), cut(a.get("text"), 140)))
    cases = t.get("test_cases") or []
    if "testsum" in parts and cases:
        count = {}
        for c in cases:
            st = clean(c.get("status")) or "?"
            count[st] = count.get(st, 0) + 1
        out.append("tests: " + ", ".join("%d %s" % (n, k) for k, n in sorted(count.items())))
        rest = [c for c in cases if c.get("status") != "pass"]
        for c in rest[:10]:
            out.append("%s %s %s" % (clean(c.get("code")) or "?", clean(c.get("status")) or "?", cut(c.get("title"), 70)))
        if len(rest) > 10:
            out.append("... %d more not passing (show --only tests lists them all)" % (len(rest) - 10))
    if "tests" in parts:
        for c in cases:
            out.append("%s %s %s" % (clean(c.get("code")) or "?", clean(c.get("status")) or "?", cut(c.get("title"), 120)))
    if "comments" in parts:
        live = [c for c in (t.get("comments") or []) if not c.get("deleted_at")]
        for c in live[-5:]:
            out.append("comment %s: %s" % (cut(c.get("author"), 40) or "?", cut(c.get("text"), 300)))
    if "log" in parts:
        for w in (t.get("work_log") or [])[-5:]:
            out.append("log %s %s: %s" % (clean(w.get("kind")), cut(w.get("author"), 40) or "?", cut(w.get("note"), 300)))
    if len(out) == (1 if "head" in parts else 0):
        out.append("(nothing to show in this view)")
    return "\n".join(line.rstrip() for line in out)


def set_status(key, status):
    if status not in STATUSES:
        raise Fail("status must be one of: " + ", ".join(STATUSES))
    call("PATCH", "/tickets/%s/status" % key, {"status": status})
    return "ok %s status %s" % (key, status)


def opts(args, names):
    """Split `--name value` options off a list; returns (positional, {name: value})."""
    pos, got, i = [], {}, 0
    while i < len(args):
        a = args[i]
        if a.startswith("--") and a[2:] in names:
            if i + 1 >= len(args):
                raise Fail("%s needs a value" % a)
            got[a[2:]] = args[i + 1]
            i += 2
        else:
            pos.append(a)
            i += 1
    return pos, got


def need(pos, n, usage):
    if len(pos) != n:
        raise Fail("usage: kb.py " + usage)
    return pos


def last_index(items, field, text):
    """1-based position of the newest item with this text (the one we just added), else the last."""
    for i in range(len(items) - 1, -1, -1):
        if items[i].get(field) == text:
            return i + 1
    return len(items)


def run(argv):
    if not argv:
        raise Fail(USAGE)
    cmd, rest = argv[0], argv[1:]
    if cmd in ("-h", "--help", "help"):
        print(USAGE)
        return None
    if cmd == "show":
        pos, o = opts(rest, ["only"])
        (key,) = need(pos, 1, "show KEY [--only desc,ac,tasks,tests,comments,log]")
        only = [x.strip() for x in o["only"].split(",") if x.strip()] if "only" in o else None
        if only is not None:
            bad = [x for x in only if x not in PARTS]
            if bad or not only:
                raise Fail("unknown part %s: use %s" % (", ".join(bad) or "(none)", ", ".join(PARTS[1:])))
        return view(ticket(key_of(key)), only)
    if cmd == "start":
        (key,) = need(rest, 1, "start KEY")
        key = key_of(key)
        set_status(key, "in-progress")
        return view(ticket(key), None)
    if cmd == "finish":
        (key,) = need(rest, 1, "finish KEY")
        return set_status(key_of(key), "review")
    if cmd == "status":
        key, status = need(rest, 2, "status KEY STATUS")
        if status not in STATUSES:
            raise Fail("status must be one of: " + ", ".join(STATUSES))
        return set_status(key_of(key), status)
    if cmd == "log":
        pos, o = opts(rest, ["kind", "role"])
        key, text = need(pos, 2, "log KEY TEXT [--kind K] [--role R]")
        kind, role = o.get("kind", "investigation"), o.get("role", "Developer")
        if kind not in KINDS or role not in ROLES:
            raise Fail("kind is one of %s; role one of %s" % (", ".join(KINDS), ", ".join(ROLES)))
        key = key_of(key)
        call("POST", "/tickets/%s/work-log" % key, {"author": AUTHOR, "role": role, "note": text_ok(text, "log"), "kind": kind})
        return "ok %s log %s" % (key, kind)
    if cmd == "comment":
        key, text = need(rest, 2, "comment KEY TEXT")
        key = key_of(key)
        call("POST", "/tickets/%s/comments" % key, {"author": AUTHOR, "text": text_ok(text, "comment")})
        return "ok %s comment" % key
    if cmd in ("ac-add", "task-add"):
        key, text = need(rest, 2, cmd + " KEY TEXT")
        key = key_of(key)
        what, field, route = ("ac", "acceptance_criteria", "acceptance-criteria") if cmd == "ac-add" else ("task", "sub_tasks", "sub-tasks")
        t = call("POST", "/tickets/%s/%s" % (key, route), {"text": text_ok(text, what)}, want_object=True)
        return "ok %s %s %d" % (key, what, last_index(t.get(field) or [], "text", text))
    if cmd in ("ac", "task"):
        key, n, state = need(rest, 3, cmd + " KEY N done|open")
        if state not in ("done", "open"):
            raise Fail("state is done or open")
        key = key_of(key)
        field, route = ("acceptance_criteria", "acceptance-criteria") if cmd == "ac" else ("sub_tasks", "sub-tasks")
        item = nth(ticket(key).get(field) or [], n, cmd)
        if bool(item.get("done")) != (state == "done"):
            call("PATCH", "/tickets/%s/%s/%s/toggle" % (key, route, urllib.parse.quote(str(item["id"]), safe="")))
        return "ok %s %s %s %s" % (key, cmd, n, state)
    if cmd == "test-add":
        pos, o = opts(rest, ["steps", "expected"])
        key, title = need(pos, 2, "test-add KEY TITLE [--steps S] [--expected E]")
        key = key_of(key)
        body = {"title": text_ok(title, "test title")}
        if "steps" in o:
            body["description"] = o["steps"]
        if "expected" in o:
            body["expected_result"] = o["expected"]
        t = call("POST", "/tickets/%s/test-cases" % key, body, want_object=True)
        cases = t.get("test_cases") or []
        return "ok %s test %s" % (key, clean(cases[last_index(cases, "title", title) - 1].get("code")) if cases else "?")
    if cmd == "test-run":
        pos, o = opts(rest, ["proof", "role"])
        key, code, status = need(pos, 3, "test-run KEY TC-n pass|fail [--proof P] [--role executor|tester]")
        role = o.get("role", "executor")
        if status not in ("pass", "fail") or role not in ("executor", "tester"):
            raise Fail("status is pass or fail; role is executor or tester")
        if not re.fullmatch(r"[Tt][Cc]-[0-9]+", code):
            raise Fail("%r is not a test case code (expected TC-3)" % code[:30])
        code, key = code.upper(), key_of(key)
        case = [c for c in ticket(key).get("test_cases") or [] if c.get("code") == code]
        if not case:
            raise Fail("%s has no test case %s" % (key, code))
        body = {"role": role, "status": status, "by": AUTHOR}
        if "proof" in o:
            body["proof"] = o["proof"]
        call("POST", "/tickets/%s/test-cases/%s/runs" % (key, urllib.parse.quote(str(case[0]["id"]), safe="")), body)
        return "ok %s %s %s (%s)" % (key, code, status, role)
    raise Fail("unknown command %r\n%s" % (cmd[:40], USAGE))


def main():
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(errors="replace")
        except (AttributeError, ValueError):
            pass
    try:
        out = run(sys.argv[1:])
        if out is not None:
            print(out)
    except Fail as e:
        sys.stderr.write("error: %s\n" % e)
        sys.exit(e.code)
    except KeyboardInterrupt:
        sys.exit(130)


if __name__ == "__main__":
    main()
