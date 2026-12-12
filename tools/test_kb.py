"""Tests of the `kanban-ticket` skill script (bundles/kanban-ticket/.../kb.py) against a fake board.
Case ids (TC-n) are the tester's M3 cases on KAK-6. Run: python3 -m unittest discover -s tools -p 'test_*.py'"""
import ast
import json
import os
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

KB = Path(__file__).resolve().parent.parent / "bundles/kanban-ticket/files/skills/kanban-ticket/kb.py"


def item(text, done=False):
    return {"id": str(uuid.uuid4()), "text": text, "done": done}


class Board:
    """A fake board: serves one ticket, keeps every request, and can misbehave."""

    def __init__(self):
        self.reqs = []
        self.mode = None
        self.t = {
            "id": "KAK-6", "status": "review", "priority": "high", "title": "A ticket",
            "description": "line one\nline two",
            "acceptance_criteria": [item("first criterion", True), item("second criterion")],
            "sub_tasks": [item("step one", True), item("step two")],
            "test_cases": [
                {"id": str(uuid.uuid4()), "code": "TC-1", "title": "passes", "status": "pass"},
                {"id": str(uuid.uuid4()), "code": "TC-2", "title": "fails", "status": "fail"},
                {"id": str(uuid.uuid4()), "code": "TC-3", "title": "waits", "status": "pending"},
            ],
            "comments": [], "work_log": [],
        }
        board = self

        class H(BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def handle_any(self):
                n = int(self.headers.get("Content-Length") or 0)
                raw = self.rfile.read(n) if n else b""
                body = json.loads(raw) if raw else None
                board.reqs.append((self.command, self.path, body))
                send = lambda code, data, ctype="application/json": (
                    self.send_response(code), self.send_header("Content-Type", ctype),
                    self.send_header("Content-Length", str(len(data))), self.end_headers(), self.wfile.write(data))
                m = board.mode
                if m == "sleep":
                    time.sleep(30)
                if m == "500":
                    return send(500, b"<html>" + b"x" * 5000 + b"</html>", "text/html")
                if m == "404":
                    return send(404, b'{"detail":"not found"}')
                if m == "notjson":
                    return send(200, b"not json")
                if m == "empty":
                    return send(200, b"")
                if m == "array":
                    return send(200, b"[]")
                if m == "redirect":
                    self.send_response(302)
                    self.send_header("Location", "http://example.invalid/")
                    self.send_header("Content-Length", "0")
                    self.end_headers()
                    return
                if m == "drop":
                    self.connection.close()
                    return
                send(200, json.dumps(board.apply(self.command, self.path, body)).encode())

            do_GET = do_POST = do_PATCH = handle_any

        self.srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
        self.port = self.srv.server_address[1]
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()

    def apply(self, method, path, body):
        t, parts = self.t, path.strip("/").split("/")
        if method == "PATCH" and parts[-1] == "status":
            t["status"] = body["status"]
        elif method == "POST" and parts[-1] == "work-log":
            t["work_log"].append(dict(body, kind=body.get("kind")))
            t["work_log"][-1]["note"] = body["note"]
        elif method == "POST" and parts[-1] == "comments":
            t["comments"].append(body)
        elif method == "POST" and parts[-1] == "acceptance-criteria":
            t["acceptance_criteria"].append(item(body["text"]))
        elif method == "POST" and parts[-1] == "sub-tasks":
            t["sub_tasks"].append(item(body["text"]))
        elif method == "PATCH" and parts[-1] == "toggle":
            lst = t["acceptance_criteria"] if parts[-3] == "acceptance-criteria" else t["sub_tasks"]
            for i in lst:
                if i["id"] == parts[-2]:
                    i["done"] = not i["done"]
        elif method == "POST" and parts[-1] == "test-cases":
            t["test_cases"].append({"id": str(uuid.uuid4()), "code": "TC-%d" % (len(t["test_cases"]) + 1),
                                    "title": body["title"], "status": "pending"})
        elif method == "POST" and parts[-1] == "runs":
            for c in t["test_cases"]:
                if c["id"] == parts[-2]:
                    c["status"] = body["status"]
        return t

    def stop(self):
        self.srv.shutdown()

    def writes(self):
        return [r for r in self.reqs if r[0] != "GET"]


class KbTest(unittest.TestCase):
    def setUp(self):
        self.b = Board()
        self.addCleanup(self.b.stop)
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)

    def kb(self, *args, env=None, timeout=60):
        e = {"PATH": os.environ.get("PATH", ""), "HOME": self.tmp.name, "KANBAN_PORT": str(self.b.port)}
        e.update(env or {})
        p = subprocess.run([sys.executable, "-I", str(KB), *args], capture_output=True, text=True, env=e, timeout=timeout)
        return p.returncode, p.stdout, p.stderr


class Reading(KbTest):
    def test_tc58_default_view_format(self):
        c, out, err = self.kb("show", "KAK-6")
        self.assertEqual(c, 0, err)
        lines = out.splitlines()
        self.assertEqual(lines[0], "KAK-6 [review] high: A ticket")
        self.assertIn("ac 1 [x] first criterion", lines)
        self.assertIn("ac 2 [ ] second criterion", lines)
        self.assertIn("task 1 [x] step one", lines)
        self.assertIn("task 2 [ ] step two", lines)
        self.assertIn("tests: 1 fail, 1 pass, 1 pending", lines)
        self.assertIn("TC-2 fail fails", lines)
        self.assertIn("TC-3 pending waits", lines)
        self.assertNotIn("TC-1 pass passes", lines)
        self.assertEqual(self.b.reqs, [("GET", "/tickets/KAK-6", None)])

    def fat(self):
        t = self.b.t
        t["acceptance_criteria"] = [item("a" * 100) for _ in range(7)]
        t["sub_tasks"] = [item("b" * 100) for _ in range(7)]
        t["test_cases"] = [{"id": str(i), "code": "TC-%d" % i, "title": "t" * 80, "status": "fail" if i <= 7 else "pass"} for i in range(1, 51)]

    def test_tc59_size_stays_small_for_a_big_ticket(self):
        self.fat()
        # 7 failing cases and none pending: all 7 listed. Make 20 not passing to test the cut.
        for c in self.b.t["test_cases"][:20]:
            c["status"] = "fail"
        c, out, _ = self.kb("show", "KAK-6")
        self.assertLess(len(out), 2500)
        self.assertEqual(sum(1 for l in out.splitlines() if l.startswith("TC-")), 10)
        self.assertIn("... 10 more not passing", out)

    def test_tc60_only_tests_lists_everything(self):
        self.fat()
        c, out, _ = self.kb("show", "KAK-6", "--only", "tests")
        self.assertEqual(len(out.splitlines()), 50)
        self.assertNotIn("ac 1", out)

    def test_tc61_comments_and_log_are_cut(self):
        self.b.t["comments"] = [{"author": "A", "text": "c%d" % i} for i in range(7)] + [{"author": "A", "text": "x" * 1000}, {"author": "A", "text": "gone", "deleted_at": "2020"}]
        self.b.t["work_log"] = [{"author": "B", "kind": "fix_attempt", "note": "n%d" % i} for i in range(8)]
        _, out, _ = self.kb("show", "KAK-6", "--only", "comments")
        lines = out.splitlines()
        self.assertEqual(len(lines), 5)
        self.assertNotIn("gone", out)
        self.assertTrue(all(len(l) <= 320 for l in lines), [len(l) for l in lines])
        _, out, _ = self.kb("show", "KAK-6", "--only", "log")
        self.assertEqual(out.splitlines()[-1], "log fix_attempt B: n7")
        self.assertEqual(len(out.splitlines()), 5)

    def test_tc62_desc_combined_and_unknown_parts(self):
        _, out, _ = self.kb("show", "KAK-6", "--only", "desc")
        self.assertEqual(out.splitlines(), ["line one", "line two"])
        _, out, _ = self.kb("show", "KAK-6", "--only", "ac,tasks")
        self.assertEqual([l.split()[0] for l in out.splitlines()], ["ac", "ac", "task", "task"])
        c, out, err = self.kb("show", "KAK-6", "--only", "bogus")
        self.assertEqual((c, out), (2, ""))
        self.assertIn("comments", err)

    def test_tc63_empty_ticket(self):
        t = self.b.t
        t.update(acceptance_criteria=[], sub_tasks=[], test_cases=[], comments=[], work_log=[], description=None)
        for args in ([], ["--only", "comments"], ["--only", "log"], ["--only", "tests"], ["--only", "desc"]):
            c, out, err = self.kb("show", "KAK-6", *args)
            self.assertEqual(c, 0, err)
            self.assertNotIn("None", out)
        _, out, _ = self.kb("show", "KAK-6")
        self.assertEqual(out.splitlines()[0], "KAK-6 [review] high: A ticket")

    def test_tc64_nulls_and_unicode(self):
        t = self.b.t
        t.update(priority=None, title="Tiến 🤖 Việt Nam")
        t["test_cases"].append({"id": "9", "code": "TC-9", "status": "fail"})
        t["comments"] = [{"author": None, "text": "hé"}]
        c, out, err = self.kb("show", "KAK-6", env={"LANG": "C", "LC_ALL": "C"})
        self.assertEqual(c, 0, err)
        self.assertIn("-: ", out.splitlines()[0])
        self.assertTrue(all(l == l.rstrip() for l in out.splitlines()), "no trailing spaces")
        c, out, err = self.kb("show", "KAK-6", "--only", "comments", env={"LANG": "C", "LC_ALL": "C"})
        self.assertEqual(c, 0, err)

    def test_tc88_control_characters_never_reach_the_output(self):
        self.b.t["comments"] = [{"author": "x", "text": "red \x1b[31mtext\x1b[0m\tand\r\nmore"}]
        self.b.t["work_log"] = [{"author": "y", "kind": "root_cause", "note": "# md\n\n- a\n- b"}]
        _, out, _ = self.kb("show", "KAK-6", "--only", "comments,log")
        self.assertNotIn("\x1b", out)
        self.assertEqual(len(out.splitlines()), 2)

    def test_tc57_real_board_read_only(self):
        cfg = Path.home() / ".kanban-board/config.json"
        try:
            port = json.load(open(cfg))["port"]
            socket.create_connection(("127.0.0.1", port), timeout=1).close()
        except (OSError, ValueError, KeyError):
            self.skipTest("no board running here")
        p = subprocess.run([sys.executable, "-I", str(KB), "show", "KAK-6"], capture_output=True, text=True, env={"PATH": os.environ["PATH"], "HOME": str(Path.home())})
        if p.returncode == 2 and "not found" in p.stderr:
            self.skipTest("this board has no KAK-6")
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertTrue(p.stdout.startswith("KAK-6 ["), p.stdout[:80])


class Writing(KbTest):
    def test_tc65_start(self):
        c, out, _ = self.kb("start", "KAK-6")
        self.assertEqual(c, 0)
        self.assertEqual(self.b.reqs[0], ("PATCH", "/tickets/KAK-6/status", {"status": "in-progress"}))
        self.assertEqual(self.b.reqs[1][0], "GET")
        self.assertTrue(out.startswith("KAK-6 [in-progress]"), out)

    def test_tc66_finish_and_status(self):
        self.assertEqual(self.kb("finish", "KAK-6")[1].strip(), "ok KAK-6 status review")
        for s in ("testing", "done", "wont_do"):
            self.assertEqual(self.kb("status", "KAK-6", s)[1].strip(), "ok KAK-6 status " + s)
        self.assertEqual([r[2]["status"] for r in self.b.reqs], ["review", "testing", "done", "wont_do"])

    def test_tc67_bad_status_sends_nothing(self):
        for args in (["status", "KAK-6", "closed"], ["status", "KAK-6", "In-Progress"], ["status", "KAK-6", ""], ["status", "KAK-6"]):
            c, out, err = self.kb(*args)
            self.assertEqual((c, out), (2, ""), args)
            self.assertTrue(err.startswith("error:"), err)
        self.assertEqual(self.b.reqs, [])

    def test_tc68_log_defaults_and_options(self):
        self.kb("log", "KAK-6", "tried X")
        self.kb("log", "KAK-6", "cause", "--kind", "root_cause", "--role", "Developer")
        _, out, _ = self.kb("log", "KAK-6", "t", "--kind", "blocked", "--role", "Tester")
        b = [r[2] for r in self.b.reqs]
        self.assertEqual((b[0]["author"], b[0]["kind"], b[0]["role"]), ("Claude", "investigation", "Developer"))
        self.assertEqual(b[1]["kind"], "root_cause")
        self.assertEqual((b[2]["kind"], b[2]["role"]), ("blocked", "Tester"))
        self.assertEqual(out.strip(), "ok KAK-6 log blocked")

    def test_tc69_bad_log_input_sends_nothing(self):
        for args in (["x", "--kind", "bad"], ["x", "--role", "boss"], ["x", "--kind"], []):
            c, _, err = self.kb("log", "KAK-6", *args)
            self.assertEqual(c, 2, args)
            self.assertTrue(err.startswith("error:"))
        self.assertEqual(self.b.reqs, [])

    def test_tc70_author_from_env(self):
        for env, want in (({"KB_AUTHOR": "Tester Bot"}, "Tester Bot"), ({"KB_AUTHOR": ""}, "Claude"), ({"KB_AUTHOR": "Tiến 🤖"}, "Tiến 🤖")):
            self.b.reqs.clear()
            self.kb("comment", "KAK-6", "hi", env=env)
            self.assertEqual(self.b.reqs[0][2]["author"], want)

    def test_tc71_text_arrives_exactly(self):
        text = 'line1\nline2 "q" \'s\' \\ é 🚀 <b>&'
        c, out, _ = self.kb("comment", "KAK-6", text)
        self.assertEqual(self.b.reqs[0][2]["text"], text)
        self.assertEqual(out.strip(), "ok KAK-6 comment")

    def test_tc72_too_long_text_is_refused_not_cut(self):
        for cmd, limit in (("comment", 50000), ("log", 20000)):
            c, _, err = self.kb(cmd, "KAK-6", "x" * (limit + 1))
            self.assertEqual(c, 2)
            self.assertIn(str(limit), err)
        self.assertEqual(self.b.reqs, [])
        c, _, err = self.kb("comment", "KAK-6", "y" * 50000)
        self.assertEqual(c, 0, err)
        self.assertEqual(len(self.b.reqs[0][2]["text"]), 50000)
        self.assertEqual(self.kb("comment", "KAK-6", "   ")[0], 2)

    def test_tc73_added_items_print_their_number(self):
        self.assertEqual(self.kb("ac-add", "KAK-6", "new")[1].strip(), "ok KAK-6 ac 3")
        self.assertEqual(self.kb("task-add", "KAK-6", "step")[1].strip(), "ok KAK-6 task 3")
        self.assertEqual(self.b.reqs[0][2], {"text": "new"})

    def test_tc74_ac_state_is_idempotent(self):
        ids = [a["id"] for a in self.b.t["acceptance_criteria"]]
        self.kb("ac", "KAK-6", "2", "done")
        self.kb("ac", "KAK-6", "2", "done")
        self.kb("ac", "KAK-6", "1", "done")
        _, out, _ = self.kb("ac", "KAK-6", "1", "open")
        toggles = [r[1] for r in self.b.reqs if r[0] == "PATCH"]
        self.assertEqual(toggles, ["/tickets/KAK-6/acceptance-criteria/%s/toggle" % ids[1], "/tickets/KAK-6/acceptance-criteria/%s/toggle" % ids[0]])
        self.assertEqual(out.strip(), "ok KAK-6 ac 1 open")

    def test_tc75_task_number_maps_to_the_right_id(self):
        self.b.t["sub_tasks"] = [item("a"), item("b"), item("c")]
        ids = [s["id"] for s in self.b.t["sub_tasks"]]
        self.kb("task", "KAK-6", "3", "done")
        self.kb("task", "KAK-6", "3", "done")
        self.assertEqual([r[1] for r in self.b.reqs if r[0] == "PATCH"], ["/tickets/KAK-6/sub-tasks/%s/toggle" % ids[2]])

    def test_tc76_bad_numbers_and_states(self):
        for n, st in (("0", "done"), ("3", "done"), ("-1", "done"), ("abc", "done"), ("1.5", "done"), ("1", "maybe")):
            c, out, err = self.kb("ac", "KAK-6", n, st)
            self.assertEqual((c, out), (2, ""), (n, st))
            self.assertTrue(err.startswith("error:"))
        self.assertEqual(self.kb("task", "KAK-6", "99", "open")[0], 2)
        self.assertEqual([r for r in self.b.reqs if r[0] == "PATCH"], [])

    def test_tc77_test_add(self):
        self.assertEqual(self.kb("test-add", "KAK-6", "Title")[1].strip(), "ok KAK-6 test TC-4")
        self.assertEqual(self.b.reqs[0][2], {"title": "Title"})
        _, out, _ = self.kb("test-add", "KAK-6", "T2", "--steps", "a\nb", "--expected", "E")
        self.assertEqual(out.strip(), "ok KAK-6 test TC-5")
        self.assertEqual(self.b.reqs[1][2], {"title": "T2", "description": "a\nb", "expected_result": "E"})

    def test_tc78_test_run(self):
        case = self.b.t["test_cases"][2]
        _, out, _ = self.kb("test-run", "KAK-6", "TC-3", "pass")
        self.assertEqual(out.strip(), "ok KAK-6 TC-3 pass (executor)")
        _, out, _ = self.kb("test-run", "KAK-6", "TC-3", "fail", "--proof", "out", "--role", "tester", env={"KB_AUTHOR": "Bob"})
        self.assertEqual(out.strip(), "ok KAK-6 TC-3 fail (tester)")
        posts = [r for r in self.b.reqs if r[0] == "POST"]
        self.assertEqual(posts[0][1], "/tickets/KAK-6/test-cases/%s/runs" % case["id"])
        self.assertEqual(posts[0][2], {"role": "executor", "status": "pass", "by": "Claude"})
        self.assertEqual(posts[1][2], {"role": "tester", "status": "fail", "by": "Bob", "proof": "out"})

    def test_tc79_bad_test_run_input(self):
        for args in (["TC-999", "pass"], ["tc-3x", "pass"], ["3", "pass"], ["TC-3", "passed"], ["TC-3", "pass", "--role", "admin"]):
            c, out, err = self.kb("test-run", "KAK-6", *args)
            self.assertEqual((c, out), (2, ""), args)
        self.assertEqual([r for r in self.b.reqs if r[0] == "POST"], [])
        self.assertEqual(self.kb("test-run", "KAK-6", "tc-3", "pass")[0], 0, "lowercase is normalised")

    def test_tc89_only_documented_routes(self):
        for args in (["start", "KAK-6"], ["finish", "KAK-6"], ["log", "KAK-6", "x"], ["comment", "KAK-6", "x"], ["ac-add", "KAK-6", "x"],
                     ["task-add", "KAK-6", "x"], ["test-add", "KAK-6", "x"], ["ac", "KAK-6", "2", "done"], ["test-run", "KAK-6", "TC-1", "pass"]):
            self.assertEqual(self.kb(*args)[0], 0, args)
        for method, path, _ in self.b.reqs:
            self.assertIn(method, ("GET", "POST", "PATCH"))
            self.assertTrue(path.startswith("/tickets/KAK-6"), path)

    def test_tc86_parallel_writes(self):
        procs = []
        for i in range(6):
            e = {"PATH": os.environ["PATH"], "HOME": self.tmp.name, "KANBAN_PORT": str(self.b.port)}
            procs.append(subprocess.Popen([sys.executable, "-I", str(KB), "comment", "KAK-6", "n%d" % i], env=e, stdout=subprocess.PIPE, text=True))
            procs.append(subprocess.Popen([sys.executable, "-I", str(KB), "ac-add", "KAK-6", "ac%d" % i], env=e, stdout=subprocess.PIPE, text=True))
        outs = []
        for p in procs:
            outs.append((p.wait(), p.stdout.read()))
            p.stdout.close()
        self.assertTrue(all(c == 0 for c, _ in outs), outs)
        self.assertEqual(len([r for r in self.b.reqs if r[1].endswith("/comments")]), 6)
        self.assertEqual(len([r for r in self.b.reqs if r[1].endswith("/acceptance-criteria")]), 6)
        # every process names the item it added, not just the last one in the list
        ns = sorted(int(o.split()[-1]) for c, o in outs if " ac " in o)
        self.assertEqual(ns, sorted(set(ns)), "each ac-add reports its own number")


class Safety(KbTest):
    def test_tc80_odd_keys_never_reach_the_url(self):
        for key in ("../tickets/KAK-1", "KAK-6/../x", "KAK 6", "KAK-6?x=1", "KAK-6#f", "KAK%2F6", "", "KAK-6\n", "K" * 300, "KAK-", "-6"):
            c, out, err = self.kb("show", key)
            self.assertEqual((c, out), (2, ""), repr(key))
            self.assertTrue(err.startswith("error:"), err)
        self.assertEqual(self.b.reqs, [])
        self.assertEqual(self.kb("show", "kak-6")[0], 0)
        self.assertEqual(self.b.reqs[0][1], "/tickets/KAK-6")

    def test_tc81_board_not_running(self):
        s = socket.socket()
        s.bind(("127.0.0.1", 0))
        free = s.getsockname()[1]
        s.close()
        t0 = time.time()
        for args in (["show", "KAK-6"], ["comment", "KAK-6", "x"]):
            c, out, err = self.kb(*args, env={"KANBAN_PORT": str(free)})
            self.assertEqual((c, out), (2, ""))
            self.assertIn("not running", err)
            self.assertNotIn("Traceback", err)
        self.assertLess(time.time() - t0, 5)

    def test_tc82_bad_answers(self):
        for mode, code, word in (("404", 2, "not found"), ("500", 1, "refused"), ("notjson", 1, "not JSON"), ("empty", 1, "empty"),
                                 ("array", 1, "not a ticket"), ("drop", 1, "closed")):
            self.b.mode = mode
            c, out, err = self.kb("show", "KAK-6")
            self.assertEqual((c, out), (code, ""), (mode, err))
            self.assertIn(word, err, mode)
            self.assertNotIn("Traceback", err)
            self.assertLess(len(err), 400, mode)

    def test_tc83_a_slow_board_times_out(self):
        self.b.mode = "sleep"
        t0 = time.time()
        c, _, err = self.kb("show", "KAK-6", env={"KB_TIMEOUT": "1"})
        self.assertEqual(c, 1)
        self.assertIn("did not answer", err)
        self.assertLess(time.time() - t0, 10)

    def test_tc84_port_resolution(self):
        cfg = Path(self.tmp.name) / "cfg"
        cfg.mkdir()
        base = {"KANBAN_PORT": "", "KANBAN_CONFIG_DIR": str(cfg)}

        def with_cfg(text):
            (cfg / "config.json").write_text(text)

        with_cfg(json.dumps({"port": self.b.port}))
        self.assertEqual(self.kb("show", "KAK-6", env=base)[0], 0)
        with_cfg(json.dumps({"port": 1}))
        self.assertEqual(self.kb("show", "KAK-6", env=dict(base, KANBAN_PORT=str(self.b.port)))[0], 0, "env beats the file")
        for bad in ('{"port": "8080"}', '{"port": 0}', '{"port": 70000}', '{"port": -1}', '{"port": 1.5}', '{"port": null}', "{broken", "{}"):
            with_cfg(bad)
            c, out, err = self.kb("show", "KAK-6", env=base)
            self.assertEqual((c, out), (2, ""), bad)
            self.assertIn("KANBAN_PORT", err, bad)
            self.assertNotIn("Traceback", err)
        (cfg / "config.json").unlink()
        self.assertEqual(self.kb("show", "KAK-6", env=base)[0], 2)
        for bad in ("abc", "99999", "0", "-5"):
            c, _, err = self.kb("show", "KAK-6", env={"KANBAN_PORT": bad})
            self.assertEqual(c, 2, bad)
            self.assertIn("KANBAN_PORT", err)

    def test_tc85_no_redirect_no_proxy(self):
        self.b.mode = "redirect"
        c, _, err = self.kb("show", "KAK-6", env={"HTTP_PROXY": "http://127.0.0.1:1", "http_proxy": "http://127.0.0.1:1"})
        self.assertEqual(c, 1)
        self.assertIn("redirect", err)
        self.b.mode = None
        c, _, _ = self.kb("show", "KAK-6", env={"HTTP_PROXY": "http://127.0.0.1:1", "http_proxy": "http://127.0.0.1:1"})
        self.assertEqual(c, 0, "a proxy variable must not divert calls to the local board")

    def test_tc90_usage_errors(self):
        for args in ([], ["frobnicate", "KAK-6"], ["show"], ["comment", "KAK-6"], ["show", "KAK-6", "--only"], ["show", "KAK-6", "extra"]):
            c, out, err = self.kb(*args)
            self.assertEqual((c, out), (2, ""), args)
            self.assertTrue(err.startswith("error:"), err)
            self.assertNotIn("Traceback", err)
        c, out, _ = self.kb("--help")
        self.assertEqual(c, 0)
        self.assertIn("usage", out)

    def test_tc53_only_the_standard_library(self):
        tree = ast.parse(KB.read_text())
        mods = set()
        for n in ast.walk(tree):
            if isinstance(n, ast.Import):
                mods.update(a.name.split(".")[0] for a in n.names)
            elif isinstance(n, ast.ImportFrom):
                mods.add((n.module or "").split(".")[0])
        std = set(sys.stdlib_module_names) if hasattr(sys, "stdlib_module_names") else mods
        self.assertTrue(mods <= std, mods - std)


if __name__ == "__main__":
    unittest.main()
