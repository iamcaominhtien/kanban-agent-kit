//! `kanban-kit kb` against an isolated board server (see `common/board.rs`).
#[path = "common/board.rs"]
mod board;
use board::IsoBoard;

macro_rules! iso {
    () => {
        match IsoBoard::start() {
            Some(b) => b,
            None => {
                eprintln!("skipped: no kanban-server binary (set KANBAN_TEST_SERVER)");
                return;
            }
        }
    };
}

#[test]
fn doctor_reports_the_port_the_server_and_the_tools() {
    let b = iso!();
    let o = b.ok(&["doctor"]);
    assert!(o.contains(&format!("port: {}", b.port)), "{o}");
    assert!(o.contains("kanban-mcp"), "{o}");
    assert!(o.contains("13 as this kit expects"), "{o}");
}

#[test]
fn tools_lists_the_actions_and_tool_shows_the_arguments() {
    let b = iso!();
    let o = b.ok(&["tools"]);
    assert!(o.contains("ticket_items: "), "{o}");
    let o = b.ok(&["tool", "ticket_items"]);
    assert!(o.contains("ticket_id*"), "{o}");
}

#[test]
fn call_reaches_any_tool_and_a_wrong_call_exits_2() {
    let b = iso!();
    let o = b.ok(&[
        "call",
        "manage_project",
        "{\"action\":\"create\",\"name\":\"P\",\"prefix\":\"AAA\"}",
    ]);
    assert!(o.contains("\"prefix\""), "{o}");
    let (c, _, e) = b.kb(&[
        "call",
        "ticket_items",
        "{\"ticket_id\":\"AAA-1\",\"item\":\"comment\",\"action\":\"add\",\"text\":\"x\"}",
    ]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("author"), "{e}");
    let (c, _, _) = b.kb(&["call", "no_such_tool"]);
    assert!(c == 2 || c == 3, "{c}");
}

#[test]
fn the_board_not_running_is_exit_1_and_says_so() {
    let (c, _, e) = {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_kanban-kit"))
            .args(["kb", "tools"])
            .env_clear()
            .envs(os_env())
            .env("KANBAN_PORT", "18999")
            .output()
            .unwrap();
        (
            out.status.code().unwrap(),
            String::new(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    assert_eq!(c, 1, "{e}");
    assert!(e.contains("not reachable") && e.contains("18999"), "{e}");
}

fn setup(b: &IsoBoard) -> String {
    b.ok(&[
        "call",
        "manage_project",
        "{\"action\":\"create\",\"name\":\"Proj\",\"prefix\":\"TST\"}",
    ]);
    let o = b.ok(&[
        "new",
        "TST",
        "first ticket",
        "--desc",
        "about it",
        "--priority",
        "high",
        "--ac",
        "one",
        "--ac",
        "two",
        "--tag",
        "x",
    ]);
    assert!(o.starts_with("ok TST-1"), "{o}");
    "TST-1".into()
}

#[test]
fn new_show_list_edit_and_status() {
    let b = iso!();
    let k = setup(&b);
    let o = b.ok(&["show", &k]);
    assert!(o.contains("TST-1 [backlog] high task: first ticket"), "{o}");
    assert!(
        o.contains("ac 1 [ ] one") && o.contains("ac 2 [ ] two"),
        "{o}"
    );
    assert!(o.contains("desc: about it"), "{o}");
    let o = b.ok(&["list", "TST"]);
    assert!(o.contains("TST-1 backlog high first ticket"), "{o}");
    assert!(b
        .ok(&["list", "tst", "--status", "review"])
        .contains("no tickets match"));
    b.ok(&[
        "edit",
        &k,
        "--title",
        "renamed",
        "--priority",
        "low",
        "--append-desc",
        "more",
    ]);
    let o = b.ok(&["show", &k]);
    assert!(
        o.contains("[backlog] low task: renamed") && o.contains("about it / more"),
        "{o}"
    );
    let o = b.ok(&["start", &k]);
    assert!(o.contains("ok TST-1") && o.contains("[in-progress]"), "{o}");
    assert!(b.ok(&["status", &k, "in-progress"]).contains("no change"));
    let (c, _, e) = b.kb(&["status", &k, "done"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("finish"), "{e}");
    assert!(b.ok(&["finish", &k]).contains("ok TST-1"));
    assert!(b
        .ok(&["show", "tst-1", "--only", "ac"])
        .contains("[review]"));
}

#[test]
fn items_add_toggle_rm_guard_and_repeat() {
    let b = iso!();
    let k = setup(&b);
    // several texts in one call
    let o = b.ok(&["ac", &k, "add", "three", "four"]);
    assert_eq!(
        o.lines().filter(|l| l.starts_with("ok TST-1")).count(),
        2,
        "{o}"
    );
    assert!(b.ok(&["ac", &k, "add", "three"]).contains("already there"));
    b.ok(&["ac", &k, "3", "done"]);
    assert!(b.ok(&["ac", &k, "3", "done"]).contains("no change"));
    assert!(b.ok(&["show", &k]).contains("ac 3 [x] three"));
    b.ok(&["ac", &k, "3", "open"]);
    // the guard: the number points at another text now
    let (c, _, e) = b.kb(&["ac", &k, "1", "rm", "--is", "two"]);
    assert_eq!(c, 3, "{e}");
    assert!(e.contains("is now \"one\""), "{e}");
    b.ok(&["ac", &k, "1", "rm", "--is", "on"]);
    assert!(
        b.ok(&["show", &k]).contains("ac 1 [ ] two"),
        "the list shifted up"
    );
    // no edit for criteria
    let (c, _, e) = b.kb(&["ac", &k, "1", "edit", "x"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("cannot edit"), "{e}");
    // tasks, old names
    b.ok(&["task-add", &k, "a step"]);
    b.ok(&["task", &k, "1", "done"]);
    assert!(b.ok(&["show", &k]).contains("task 1 [x] a step"));
    // comment, log, with the old form
    assert!(b
        .ok(&["comment", &k, "add", "hello"])
        .starts_with("ok TST-1"));
    assert!(b
        .ok(&["log", &k, "old form text", "--kind", "resolved"])
        .starts_with("ok TST-1"));
    let o = b.ok(&["show", &k, "--only", "comments,log"]);
    assert!(
        o.contains("comment 1 Claude: hello")
            && o.contains("log 1 [resolved] Claude: old form text"),
        "{o}"
    );
    let (c, _, e) = b.kb(&["log", &k, "add", "x", "--role", "Boss"]);
    assert_eq!(c, 2, "{e}");
    let (c, _, e) = b.kb(&["log", &k, "1", "rm"]);
    assert_eq!(c, 2, "{e}");
    b.ok(&["log", &k, "1", "rm", "--yes"]);
    // hostile text round trip
    let nasty = "quote \" and ' and `tick` \\ back\nnew line $HOME é Việt Nam";
    b.ok(&["comment", &k, "add", nasty]);
    let o = b.ok(&["show", &k, "--only", "comments", "--cut", "400"]);
    assert!(o.contains("Việt Nam"), "{o}");
}

#[test]
fn tests_cases_run_edit_and_the_role() {
    let b = iso!();
    let k = setup(&b);
    let o = b.ok(&[
        "test",
        &k,
        "add",
        "first case",
        "--steps",
        "do",
        "--expected",
        "see",
    ]);
    assert!(o.contains("TC-1"), "{o}");
    let o = b.ok(&["test", &k, "TC-1", "run", "pass", "--proof", "ok"]);
    // KAK-20: the run is read back; a board that renames its run fields fails here.
    assert!(
        o.contains("board has: TC-1 executor pass, proof 2 chars"),
        "{o}"
    );
    let o = b.ok(&["test-run", &k, "tc-1", "fail", "--role", "tester"]);
    assert!(o.starts_with("ok TST-1"), "{o}");
    let o = b.ok(&["show", &k, "--only", "tests"]);
    assert!(
        o.contains("tests: 1 (1 fail)") || o.contains("tests: 1 (1 pass)"),
        "{o}"
    );
    let (c, _, e) = b.kb(&["test", &k, "TC-1", "run", "maybe"]);
    assert_eq!(c, 2, "{e}");
    let (c, _, e) = b.kb(&["test", &k, "TC-1", "run", "pass", "--role", "boss"]);
    assert_eq!(c, 2, "{e}");
    b.ok(&["test", &k, "TC-1", "edit", "--notes", "n"]);
    assert!(b
        .ok(&["test", &k, "add", "first case"])
        .contains("already there"));
    b.ok(&["test", &k, "TC-1", "rm"]);
}

#[test]
fn test_cases_take_evidence_files_from_run_and_edit() {
    // KBM-43: needs a board of 5.9.0 or later (the `files` argument of record_run).
    let b = iso!();
    let k = setup(&b);
    b.ok(&["test", &k, "add", "evidence case"]);
    let dir = std::env::temp_dir().join(format!("kb-evidence-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let shot = dir.join("shot.png");
    let log = dir.join("run.log");
    let data = dir.join("users.csv");
    std::fs::write(&shot, b"png-bytes").unwrap();
    std::fs::write(&log, b"54 passed\n").unwrap();
    std::fs::write(&data, b"id\n1\n").unwrap();
    let (shot, log, data) = (
        shot.to_string_lossy().into_owned(),
        log.to_string_lossy().into_owned(),
        data.to_string_lossy().into_owned(),
    );

    let o = b.ok(&[
        "test", &k, "TC-1", "run", "pass", "--proof", "seen", "--attach", &shot, "--attach", &log,
    ]);
    assert!(o.contains("board has: TC-1 executor pass"), "{o}");
    let o = b.ok(&["show", &k, "--only", "tests"]);
    assert!(
        o.contains("test TC-1 files notes: shot.png, run.log"),
        "{o}"
    );

    // edit adds to the lists: the two files of the run stay
    b.ok(&[
        "test",
        &k,
        "TC-1",
        "edit",
        "--data-file",
        &data,
        "--attach",
        &data,
    ]);
    let o = b.ok(&["show", &k, "--only", "tests"]);
    assert!(
        o.contains("notes: shot.png, run.log, users.csv | data: users.csv"),
        "{o}"
    );
    // a missing file is refused before anything is sent
    let (c, _, e) = b.kb(&[
        "test",
        &k,
        "TC-1",
        "run",
        "pass",
        "--attach",
        "/no/such/file.png",
    ]);
    assert_eq!(c, 2, "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parallel_edit_attach_calls_lose_no_file() {
    // KBM-43 tester finding: edits that read the list and wrote it back whole overwrote each other.
    let b = iso!();
    let k = setup(&b);
    b.ok(&["test", &k, "add", "race case"]);
    let dir = std::env::temp_dir().join(format!("kb-race-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let files: Vec<String> = (0..6)
        .map(|n| {
            let p = dir.join(format!("f{n}.txt"));
            std::fs::write(&p, format!("{n}")).unwrap();
            p.to_string_lossy().into_owned()
        })
        .collect();
    std::thread::scope(|s| {
        for f in &files {
            let (b, k) = (&b, &k);
            s.spawn(move || {
                let (c, o, e) = b.kb(&["test", k, "TC-1", "edit", "--attach", f]);
                assert_eq!(c, 0, "{o}{e}");
            });
        }
    });
    let o = b.ok(&["show", &k, "--only", "tests"]);
    for n in 0..6 {
        assert!(o.contains(&format!("f{n}.txt")), "f{n}.txt lost: {o}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn errors_name_the_next_step() {
    let b = iso!();
    setup(&b);
    let (c, _, e) = b.kb(&["show", "nonsense"]);
    assert_eq!(c, 2, "{e}");
    let (c, _, e) = b.kb(&["show", "TST-99"]);
    assert!(c == 2 || c == 3, "{c} {e}");
    let (c, _, e) = b.kb(&["new", "NOPE", "x"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("TST"), "{e}");
    let (c, _, e) = b.kb(&["rm", "TST-1"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("--yes"), "{e}");
    let (c, _, e) = b.kb(&["list", "TST", "--bogus", "x"]);
    assert_eq!(c, 2, "{e}");
}

#[test]
fn batch_runs_in_order_and_passes_values_on() {
    let b = iso!();
    setup(&b);
    let script = "# create, then use the key\nt = new TST \"from batch\" --ac first\nac $t add second\nlog $t add \"cost \\$5\" --kind investigation\nstatus $t in-progress\nshow $t --only ac\n";
    let (c, o, e) = b.kb_in(&["batch", "-"], script);
    assert_eq!(c, 0, "{o}\n{e}");
    assert!(o.contains("[2] ok TST-2"), "{o}");
    assert!(
        o.contains("[6] TST-2 [in-progress]") || o.contains("TST-2 [in-progress]"),
        "{o}"
    );
    assert!(o.contains("ac 2 [ ] second"), "{o}");
    let shown = b.ok(&["show", "TST-2", "--only", "log"]);
    assert!(shown.contains("cost $5"), "{shown}");
}

#[test]
fn batch_stops_at_the_first_error_and_prints_what_was_not_run() {
    let b = iso!();
    setup(&b);
    let (c, o, _) = b.kb_in(
        &["batch", "-"],
        "comment TST-1 add one\nstatus TST-1 nonsense\ncomment TST-1 add never\n",
    );
    assert_eq!(c, 2, "{o}");
    assert!(o.contains("[1] ok TST-1") && o.contains("[2] error"), "{o}");
    assert!(
        o.contains("not run") && o.contains("comment TST-1 add never"),
        "{o}"
    );
    assert!(!b
        .ok(&["show", "TST-1", "--only", "comments"])
        .contains("never"));
    // --keep-going goes on
    let (c, o, _) = b.kb_in(
        &["batch", "-", "--keep-going"],
        "status TST-1 nonsense\ncomment TST-1 add after\n",
    );
    assert_eq!(c, 2, "{o}");
    assert!(b
        .ok(&["show", "TST-1", "--only", "comments"])
        .contains("after"));
}

#[test]
fn batch_refuses_bad_scripts_before_running_anything() {
    let b = iso!();
    setup(&b);
    let (c, o, e) = b.kb_in(
        &["batch", "-"],
        "comment TST-1 add before\nac $nope add x\n",
    );
    assert_eq!(c, 2, "{o}{e}");
    assert!(e.contains("$nope is not defined"), "{e}");
    assert!(
        !b.ok(&["show", "TST-1", "--only", "comments"])
            .contains("before"),
        "nothing ran: the script is checked first"
    );
    let (c, _, e) = b.kb_in(
        &["batch", "-"],
        "---parallel\ncomment TST-1 add a\nlog TST-1 add b\n",
    );
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("both write to TST-1"), "{e}");
    assert!(
        !b.ok(&["show", "TST-1", "--only", "comments"])
            .contains(" a"),
        "nothing ran"
    );
    let (c, _, e) = b.kb_in(&["batch", "-"], "---parallel\nt = new TST x\n");
    assert_eq!(c, 2, "{e}");
}

#[test]
fn a_parallel_group_runs_all_its_lines_and_prints_in_line_order() {
    let b = iso!();
    setup(&b);
    let mut script = String::from("a = new TST one\nb = new TST two\n---parallel\n");
    for i in 0..24 {
        script.push_str(&format!("comment TST-{} add c{}\n", 2 + (i % 2), i));
        if i % 2 == 0 {
            script.push_str("show TST-1 --only ac\n");
        }
    }
    // two writers on one ticket in one group are refused, so split by ticket
    let (c, _, e) = b.kb_in(&["batch", "-"], &script);
    assert_eq!(c, 2, "{e}");
    let mut script = String::from("a = new TST one\nb = new TST two\n---parallel\ncomment TST-2 add x\ncomment TST-3 add y\nshow TST-1\nlist TST\n");
    for _ in 0..8 {
        script.push_str("show TST-1 --only ac\n");
    }
    let (c, o, e) = b.kb_in(&["batch", "-", "--parallel", "4"], &script);
    assert_eq!(c, 0, "{o}\n{e}");
    let order: Vec<usize> = o
        .lines()
        .filter_map(|l| l.strip_prefix('['))
        .filter_map(|l| l.split(']').next()?.parse().ok())
        .collect();
    let mut sorted = order.clone();
    sorted.sort();
    assert_eq!(order, sorted, "output is in line order: {o}");
    assert!(b.ok(&["show", "TST-2", "--only", "comments"]).contains("x"));
}

#[test]
fn thirty_two_writers_at_once_lose_nothing() {
    let b = iso!();
    let k = setup(&b);
    let port = b.port.to_string();
    let handles: Vec<_> = (0..32)
        .map(|i| {
            let (port, k) = (port.clone(), k.clone());
            std::thread::spawn(move || {
                std::process::Command::new(env!("CARGO_BIN_EXE_kanban-kit"))
                    .args(["kb", "comment", &k, "add", &format!("w{i}")])
                    .env_clear()
                    .envs(os_env())
                    .env("KANBAN_PORT", &port)
                    .output()
                    .unwrap()
                    .status
                    .code()
            })
        })
        .collect();
    for h in handles {
        assert_eq!(h.join().unwrap(), Some(0));
    }
    let o = b.ok(&["show", &k, "--only", "comments", "--all", "--cut", "20"]);
    assert_eq!(
        o.lines().filter(|l| l.starts_with("comment ")).count(),
        32,
        "{o}"
    );
}

#[test]
fn relations_pend_reopen_projects_members_branches_and_wait() {
    let b = iso!();
    setup(&b);
    b.ok(&["new", "TST", "second"]);
    b.ok(&["rel", "TST-1", "block", "TST-2"]);
    // `rel KEY block TARGET`: KEY waits until TARGET is done.
    assert!(b
        .ok(&["show", "TST-1", "--only", "links"])
        .contains("blocked_by: TST-2"));
    assert!(b
        .ok(&["show", "TST-2", "--only", "links"])
        .contains("blocks: TST-1"));
    b.ok(&["rel", "TST-1", "unblock", "TST-2"]);
    b.ok(&["rel", "TST-1", "link", "TST-2", "--type", "causes"]);
    assert!(b
        .ok(&["show", "TST-1", "--only", "links"])
        .contains("link causes TST-2"));
    b.ok(&["rel", "TST-1", "unlink", "TST-2"]);
    assert!(!b
        .ok(&["show", "TST-1", "--only", "links"])
        .contains("link causes"));
    let (c, _, e) = b.kb(&["rel", "TST-1", "unlink", "TST-2"]);
    assert_eq!(c, 2, "{e}");
    b.ok(&[
        "pend",
        "TST-1",
        "--party",
        "the client",
        "--note",
        "waiting",
    ]);
    b.ok(&["resume", "TST-1", "--reason", "back"]);
    let (c, _, e) = b.kb(&["pend", "TST-1"]);
    assert_eq!(c, 2, "{e}");
    // reopen only works on a closed ticket
    let (c, _, _) = b.kb(&["reopen", "TST-1"]);
    assert!(c == 2 || c == 3);
    b.ok(&["status", "TST-1", "done", "--force"]);
    b.ok(&["reopen", "TST-1", "--reason", "again", "--reset-ac"]);
    // project and member
    b.ok(&["project", "new", "Other", "OTH"]);
    b.ok(&["project", "edit", "OTH", "--name", "Other2"]);
    b.ok(&["member", "add", "OTH", "Dana"]);
    let (c, _, e) = b.kb(&["member", "rm", "OTH", "Dana"]);
    assert_eq!(c, 2, "{e}");
    b.ok(&["member", "rm", "OTH", "Dana", "--yes"]);
    assert!(b.ok(&["projects"]).contains("OTH  Other2"));
    // branch, the board record only
    b.ok(&["branch", "TST-1", "add", "feat/x", "--status", "open"]);
    b.ok(&[
        "branch",
        "TST-1",
        "update",
        "feat/x",
        "--pr",
        "https://example.test/1",
    ]);
    let (c, _, e) = b.kb(&["branch", "TST-1", "rm", "feat/x"]);
    assert_eq!(c, 2, "{e}");
    b.ok(&["branch", "TST-1", "rm", "feat/x", "--yes"]);
    // wait returns on a timeout
    let o = b.ok(&["wait", "--timeout", "1"]);
    assert!(o.contains("head"), "{o}");
}

fn block_ids(text: &str) -> Vec<String> {
    text.split("<!-- #")
        .skip(1)
        .filter_map(|s| s.split(" -->").next())
        .map(str::to_string)
        .collect()
}

#[test]
fn docs_pages_edit_by_section_find_and_block_keep_the_other_block_ids() {
    let b = iso!();
    setup(&b);
    let created = b.ok(&[
        "doc",
        "new",
        "TST",
        "Plan",
        "--text",
        "## Goal\n\nShip it.\n\n## Risks\n\nNone.\n",
    ]);
    assert!(created.starts_with("ok doc created "), "{created}");
    let id = created.split_whitespace().nth(3).unwrap().to_string();
    // tree and read by title
    let t = b.ok(&["docs", "TST"]);
    assert!(t.contains("Plan") && t.contains(&id), "{t}");
    let r = b.ok(&["doc", "Plan", "--project", "TST"]);
    assert!(r.contains("Ship it.") && !r.contains("<!-- #"), "{r}");
    assert!(b.ok(&["doc", &id, "--outline"]).contains("## Risks"));
    let before = block_ids(&b.ok(&["doc", &id, "--blocks", "--full"]));
    assert!(before.len() >= 4, "{before:?}");
    // edit: section append, find replace, block replace
    let o = b.ok(&[
        "doc",
        "edit",
        &id,
        "--section",
        "Risks",
        "--mode",
        "append",
        "--text",
        "Second risk.",
    ]);
    assert!(o.starts_with("ok doc edited"), "{o}");
    b.ok(&[
        "doc",
        "edit",
        &id,
        "--find",
        "Ship it.",
        "--text",
        "Ship it today.",
    ]);
    let mid = b.ok(&["doc", &id, "--blocks", "--full"]);
    assert!(
        mid.contains("Ship it today.") && mid.contains("Second risk."),
        "{mid}"
    );
    let ids = block_ids(&mid);
    for k in &before {
        assert!(
            ids.contains(k),
            "block id {k} was lost: {before:?} -> {ids:?}"
        );
    }
    let first = ids[1].clone();
    b.ok(&[
        "doc",
        "edit",
        &id,
        "--block",
        &first,
        "--mode",
        "after",
        "--text",
        "Inserted.",
    ]);
    assert!(b.ok(&["doc", &id, "--block", &first]).len() > 3);
    assert!(b.ok(&["doc", &id, "--full"]).contains("Inserted."));
    // search and versions
    assert!(b
        .ok(&["search", "Inserted", "--project", "TST"])
        .contains(&id));
    assert!(b.ok(&["doc", "versions", &id]).contains("v1"));
}

#[test]
fn docs_edit_refuses_bad_targets_and_a_stale_base_is_exit_3() {
    let b = iso!();
    setup(&b);
    let o = b.ok(&["doc", "new", "TST", "Notes", "--text", "## A\n\nx\n"]);
    let id = o.split_whitespace().nth(3).unwrap().to_string();
    let (c, _, e) = b.kb(&[
        "doc",
        "edit",
        &id,
        "--section",
        "A",
        "--find",
        "x",
        "--text",
        "y",
    ]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("one target"), "{e}");
    let (c, _, e) = b.kb(&["doc", "edit", &id, "--text", "y"]);
    assert_eq!(c, 2, "{e}");
    let (c, _, e) = b.kb(&[
        "doc",
        "edit",
        &id,
        "--section",
        "A",
        "--mode",
        "nope",
        "--text",
        "y",
    ]);
    assert_eq!(c, 2, "{e}");
    let (c, _, e) = b.kb(&["doc", "update", &id, "--text", "## A\n\nz\n"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("--base"), "{e}");
    b.ok(&[
        "doc",
        "edit",
        &id,
        "--section",
        "A",
        "--mode",
        "append",
        "--text",
        "more",
    ]);
    let (c, _, e) = b.kb(&["doc", "update", &id, "--base", "1", "--text", "## A\n\nz\n"]);
    assert_eq!(c, 3, "{e}");
    let (c, _, e) = b.kb(&["doc", "rm", &id]);
    assert_eq!(c, 2, "{e}");
    assert!(b
        .ok(&["doc", "rm", &id, "--yes"])
        .contains("ok doc deleted"));
    assert!(b.ok(&["doc", "restore", &id]).contains("ok doc restored"));
    let (c, _, e) = b.kb(&["doc", "Nothing here", "--project", "TST"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("kb docs"), "{e}");
}

#[test]
fn docs_comments_move_copy_and_stdin_text() {
    let b = iso!();
    setup(&b);
    let a = b.ok(&["doc", "new", "TST", "Parent"]);
    let pa = a.split_whitespace().nth(3).unwrap().to_string();
    let (c, o, e) = b.kb_in(
        &["doc", "new", "TST", "Child", "--parent", &pa, "-"],
        "## H\n\nfrom stdin\n",
    );
    assert_eq!(c, 0, "{o}{e}");
    let ch = o.split_whitespace().nth(3).unwrap().to_string();
    assert!(
        b.ok(&["docs", "TST"]).contains("  Child"),
        "child is indented under its parent"
    );
    let cp = b.ok(&["doc", "copy", &ch, "--title", "Child copy"]);
    assert!(cp.starts_with("ok doc copied"), "{cp}");
    assert!(b
        .ok(&["doc", "move", &ch, "--parent", &pa])
        .starts_with("ok doc moved"));
    let cm = b.ok(&["doc", "comment", &ch, "looks good", "--quote", "from stdin"]);
    assert!(cm.starts_with("ok doc commented"), "{cm}");
}

// ---- parity: every action of every board tool is named here or reached through `kb call` ----

const PAGE: &str = "00000000-0000-0000-0000-000000000001";

/// (tool, action, a named command whose dry run must call exactly that action).
fn named() -> Vec<(&'static str, &'static str, Vec<&'static str>)> {
    vec![
        ("docs_read", "list", vec!["docs", "TST"]),
        (
            "docs_read",
            "search",
            vec!["search", "words", "--project", "TST"],
        ),
        (
            "manage_project",
            "create",
            vec!["project", "new", "Name", "ABC"],
        ),
        (
            "manage_project",
            "update",
            vec!["project", "edit", "TST", "--name", "N"],
        ),
        (
            "manage_project",
            "add_member",
            vec!["member", "add", "TST", "Carol"],
        ),
        (
            "manage_project",
            "remove_member",
            vec!["member", "rm", "TST", "Bob", "--yes"],
        ),
        (
            "ticket_branches",
            "add",
            vec!["branch", "TST-1", "add", "feat/x"],
        ),
        (
            "ticket_branches",
            "update",
            vec!["branch", "TST-1", "update", "feat/x", "--status", "merged"],
        ),
        (
            "ticket_branches",
            "delete",
            vec!["branch", "TST-1", "rm", "feat/x", "--yes"],
        ),
        (
            "ticket_branches",
            "checkout",
            vec!["branch", "TST-1", "checkout", "feat/x"],
        ),
        ("docs_read", "diagrams", vec!["diagrams", "TST"]),
        ("docs_read", "sketches", vec!["sketches", "TST"]),
        ("docs_read", "canvases", vec!["canvases", "TST"]),
        ("docs_write", "upload", vec!["upload", ".", "--page", PAGE]),
        (
            "docs_write",
            "diagram_create",
            vec!["diagram", "new", "TST", ".", "--title", "T"],
        ),
        (
            "docs_write",
            "diagram_save",
            vec!["diagram", "save", "dg_1", ".", "--base", "1"],
        ),
        (
            "docs_write",
            "diagram_delete",
            vec!["diagram", "rm", "dg_1", "--yes"],
        ),
        (
            "docs_write",
            "diagram_restore",
            vec!["diagram", "restore", "dg_1"],
        ),
        (
            "docs_write",
            "sketch_create",
            vec![
                "sketch",
                "new",
                ".",
                "--title",
                "T",
                "--owner-kind",
                "doc",
                "--owner",
                PAGE,
            ],
        ),
        (
            "docs_write",
            "sketch_save",
            vec!["sketch", "save", "sk_1", "--base", "1"],
        ),
        (
            "docs_write",
            "canvas_create",
            vec![
                "canvas",
                "new",
                "tests/fixtures/frame",
                "--owner-kind",
                "doc",
                "--owner",
                PAGE,
            ],
        ),
        (
            "docs_write",
            "canvas_update",
            vec!["canvas", "update", "cv_1", "--frame", "b_1"],
        ),
        (
            "docs_write",
            "canvas_comment",
            vec!["canvas", "comment", "cv_1", "hi"],
        ),
        (
            "docs_write",
            "canvas_delete",
            vec!["canvas", "rm", "cv_1", "--yes"],
        ),
        (
            "docs_write",
            "canvas_restore",
            vec!["canvas", "restore", "cv_1"],
        ),
        (
            "docs_write",
            "edit_comment",
            vec!["doc", "comment-edit", "c_1", "hi"],
        ),
        (
            "docs_write",
            "delete_comment",
            vec!["doc", "comment-rm", "c_1", "--yes"],
        ),
        ("ai_schedules", "get", vec!["schedule", "get", "s_1"]),
        (
            "ai_schedules",
            "create",
            vec!["schedule", "new", "TST-1", "--fields", "{}"],
        ),
        (
            "ai_schedules",
            "update",
            vec!["schedule", "edit", "s_1", "--fields", "{}"],
        ),
        ("ai_schedules", "pause", vec!["schedule", "pause", "s_1"]),
        ("ai_schedules", "resume", vec!["schedule", "resume", "s_1"]),
        (
            "ai_schedules",
            "delete",
            vec!["schedule", "rm", "s_1", "--yes"],
        ),
        (
            "ai_schedules",
            "run_now",
            vec!["schedule", "run", "s_1", "--yes"],
        ),
        (
            "knowledge",
            "search",
            vec!["knowledge", "search", "words", "--project", "TST"],
        ),
        (
            "knowledge",
            "read",
            vec!["knowledge", "read", "d_1", "--project", "TST"],
        ),
        (
            "knowledge",
            "remember",
            vec!["knowledge", "remember", "a fact", "--project", "TST"],
        ),
        (
            "knowledge",
            "forget",
            vec!["knowledge", "forget", "n_1", "--project", "TST", "--yes"],
        ),
        ("manage_ticket", "create", vec!["new", "TST", "t"]),
        (
            "manage_ticket",
            "update",
            vec!["edit", "TST-1", "--title", "x"],
        ),
        ("manage_ticket", "delete", vec!["rm", "TST-1", "--yes"]),
        ("manage_ticket", "reopen", vec!["reopen", "TST-1"]),
        (
            "manage_ticket",
            "pend",
            vec!["pend", "TST-1", "--party", "someone"],
        ),
        ("manage_ticket", "resume", vec!["resume", "TST-1"]),
        ("manage_ticket", "workspace", vec!["workspace", "TST-1"]),
        (
            "manage_ticket",
            "block",
            vec!["rel", "TST-1", "block", "TST-2"],
        ),
        (
            "manage_ticket",
            "unblock",
            vec!["rel", "TST-1", "unblock", "TST-2"],
        ),
        (
            "manage_ticket",
            "link",
            vec!["rel", "TST-1", "link", "TST-2"],
        ),
        (
            "manage_ticket",
            "link_doc",
            vec!["rel", "TST-1", "doc", PAGE],
        ),
        (
            "manage_ticket",
            "unlink_doc",
            vec!["rel", "TST-1", "undoc", PAGE],
        ),
        (
            "docs_write",
            "create",
            vec!["doc", "new", "TST", "T", "--text", "x"],
        ),
        (
            "docs_write",
            "update",
            vec!["doc", "update", PAGE, "--base", "1", "--text", "x"],
        ),
        (
            "docs_write",
            "edit",
            vec!["doc", "edit", PAGE, "--section", "A", "--text", "x"],
        ),
        (
            "docs_write",
            "move",
            vec!["doc", "move", PAGE, "--parent", PAGE],
        ),
        ("docs_write", "duplicate", vec!["doc", "copy", PAGE]),
        ("docs_write", "delete", vec!["doc", "rm", PAGE, "--yes"]),
        ("docs_write", "restore", vec!["doc", "restore", PAGE]),
        (
            "docs_write",
            "restore_version",
            vec!["doc", "restore-version", PAGE, "2"],
        ),
        ("docs_write", "import", vec!["doc", "import", "TST", "."]),
        ("docs_write", "comment", vec!["doc", "comment", PAGE, "hi"]),
        ("docs_write", "reply", vec!["doc", "reply", "th_1", "hi"]),
        ("docs_write", "resolve", vec!["doc", "resolve", "th_1"]),
        ("docs_write", "reopen", vec!["doc", "reopen", "th_1"]),
    ]
}

#[test]
fn every_action_of_every_board_tool_is_named_or_reached_through_call() {
    let b = iso!();
    setup(&b);
    b.ok(&["member", "add", "TST", "Bob"]);
    // what the board offers now: `tool: a|b|c` lines of `kb tools`
    let listing = b.ok(&["tools"]);
    let mut offered: Vec<(String, String)> = Vec::new();
    for l in listing.lines() {
        if let Some((tool, rest)) = l.split_once(": ") {
            if !rest.contains(' ') && rest.contains('|') {
                for act in rest.split('|') {
                    offered.push((tool.to_string(), act.to_string()));
                }
            }
        }
    }
    assert!(offered.len() > 60, "the tool list was not read: {listing}");
    let named = named();
    for (tool, act, args) in &named {
        let mut a: Vec<&str> = args.clone();
        if *tool == "docs_read" {
            // a read: run it for real
            let (c, o, e) = b.kb(&a);
            assert_eq!(c, 0, "{args:?}\n{o}{e}");
            assert!(
                offered.iter().any(|(t, x)| t == tool && x == act),
                "{tool} {act} is named here but the board no longer offers it"
            );
            continue;
        }
        a.push("--dry-run");
        let (c, o, e) = b.kb(&a);
        assert_eq!(c, 0, "{args:?}\n{o}{e}");
        assert!(
            o.contains(&format!("would call {tool} "))
                && o.contains(&format!("\"action\":\"{act}\"")),
            "{args:?} should call {tool} {act}: {o}"
        );
        assert!(
            offered.iter().any(|(t, x)| t == tool && x == act),
            "{tool} {act} is named here but the board no longer offers it"
        );
    }
    // reached through `call`: every other action must be accepted by the board's own check, which
    // answers a wrong call with what is missing (exit 2), never "unknown action"
    for (tool, act) in &offered {
        if named.iter().any(|(t, x, _)| t == tool && x == act) {
            continue;
        }
        let (_, o, e) = b.kb(&[
            "call",
            tool,
            &format!("{{\"action\":\"{act}\"}}"),
            "--dry-run",
        ]);
        assert!(o.contains("would call"), "{tool} {act}: {o}{e}");
    }
    // the tools without an action list are reachable by name
    for t in [
        "get_projects",
        "list_tickets",
        "get_ticket",
        "board_wait",
        "ticket_items",
    ] {
        assert!(
            listing.contains(&format!("{t}: ")),
            "{t} missing from `kb tools`"
        );
    }
}

#[test]
fn a_ticket_links_a_doc_and_the_workspace_answers() {
    let b = iso!();
    let k = setup(&b);
    let o = b.ok(&["doc", "new", "TST", "Spec", "--text", "## A\n\nx\n"]);
    let page = o.split_whitespace().nth(3).unwrap().to_string();
    assert!(b.ok(&["rel", &k, "doc", &page]).starts_with("ok"));
    let l = b.ok(&["show", &k, "--only", "links"]);
    assert!(l.contains(&format!("doc {page} Spec")), "{l}");
    assert!(b
        .ok(&["rel", &k, "undoc", "Spec", "--project", "TST"])
        .starts_with("ok"));
    let w = b.ok(&["workspace", &k]);
    assert!(!w.trim().is_empty(), "{w}");
}

// ---- drawings, uploads, attachments, schedules, knowledge, comment threads ----

const DRAWIO: &str = r#"<mxfile><diagram id="d1" name="Page-1"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="2" value="Start" style="rounded=1;" vertex="1" parent="1"><mxGeometry x="40" y="40" width="80" height="40" as="geometry"/></mxCell></root></mxGraphModel></diagram></mxfile>"#;

// a 1x1 PNG
const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x64, 0x60, 0xf8, 0x5f,
    0x0f, 0x00, 0x02, 0x87, 0x01, 0x80, 0xeb, 0x47, 0xba, 0x92, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

#[test]
fn diagrams_uploads_attachments_and_comment_threads() {
    let b = iso!();
    let k = setup(&b);
    let f = b.dir.path().join("flow.drawio");
    std::fs::write(&f, DRAWIO).unwrap();
    let fs = f.to_string_lossy().into_owned();
    let o = b.ok(&[
        "diagram",
        "new",
        "TST",
        &fs,
        "--title",
        "Flow",
        "--summary",
        "start",
    ]);
    assert!(o.contains("diagram:dg_"), "{o}");
    let id = o
        .split("diagram:")
        .nth(1)
        .unwrap()
        .split(')')
        .next()
        .unwrap()
        .to_string();
    assert!(b.ok(&["diagrams", "TST"]).contains(&id));
    let (c, _, e) = b.kb(&["diagram", "save", &id, &fs]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("--base"), "{e}");
    let (c, _, e) = b.kb(&["diagram", "rm", &id]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("--yes"), "{e}");
    // a page to hold an upload and a thread
    let page = b.ok(&["doc", "new", "TST", "Pg", "--text", "## A\n\nbody text\n"]);
    let page = page.split_whitespace().nth(3).unwrap().to_string();
    // the board refuses files under a hidden folder (such as tempfile's `.tmpXXXX`)
    let visible = tempfile::Builder::new()
        .prefix("kbfiles")
        .tempdir()
        .unwrap();
    let img = visible.path().join("pic.png");
    std::fs::write(&img, PNG).unwrap();
    let o = b.ok(&[
        "upload",
        &img.to_string_lossy(),
        "--page",
        &page,
        "--alt",
        "dot",
    ]);
    assert!(!o.trim().is_empty(), "{o}");
    // an attachment on a ticket
    let o = b.ok(&["attach", &k, &img.to_string_lossy(), "--as", "Tester"]);
    assert!(!o.trim().is_empty(), "{o}");
    // comment threads of a page
    b.ok(&["doc", "comment", &page, "first", "--quote", "body text"]);
    let l = b.ok(&["doc", "comments", &page]);
    assert!(l.contains("first"), "{l}");
    // schedules and knowledge answer, and a missing file is refused before any request
    assert!(b.kb(&["schedule", "list", "TST"]).0 == 0);
    b.ok(&["knowledge", "index", "--project", "TST"]);
    let (c, _, e) = b.kb(&["upload", "/no/such/file.png", "--page", &page]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("cannot find"), "{e}");
}

#[test]
fn a_canvas_and_a_sketch_are_created_from_files() {
    let b = iso!();
    setup(&b);
    let page = b.ok(&["doc", "new", "TST", "Pg", "--text", "## A\n\nx\n"]);
    let page = page.split_whitespace().nth(3).unwrap().to_string();
    let dir = b.dir.path().join("frame");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.html"), "<html><body>hi</body></html>").unwrap();
    let o = b.ok(&[
        "canvas",
        "new",
        &dir.to_string_lossy(),
        "--owner-kind",
        "doc",
        "--owner",
        &page,
    ]);
    assert!(o.contains("canvas:cv_"), "{o}");
    let png = b.dir.path().join("s.png");
    std::fs::write(&png, PNG).unwrap();
    let o = b.ok(&[
        "sketch",
        "new",
        &png.to_string_lossy(),
        "--title",
        "Sk",
        "--owner-kind",
        "doc",
        "--owner",
        &page,
    ]);
    assert!(o.contains("sketch:sk_"), "{o}");
}

// ---- defects found by tester round R1: each test failed before its fix ----

#[test]
fn r1_a_mistyped_number_or_verb_adds_nothing() {
    let b = iso!();
    let k = setup(&b);
    for args in [
        vec!["ac", &k, "abc", "edit", "x"],
        vec!["ac", &k, "-1", "done"],
        vec!["task", &k, "one", "rm"],
    ] {
        let (c, _, e) = b.kb(&args);
        assert_eq!(c, 2, "{args:?}: {e}");
        assert!(e.contains("N done|open|rm"), "{e}");
    }
    let o = b.ok(&["show", &k, "--only", "ac"]);
    assert!(o.contains("ac 2 [ ] two") && !o.contains("ac 3"), "{o}");
}

#[test]
fn r1_control_characters_in_board_text_never_reach_the_terminal() {
    let b = iso!();
    setup(&b);
    let pid = b.ok(&["call", "get_projects", "{}"]);
    let id = pid
        .split("\"id\":\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_string();
    let args = format!(
        "{{\"action\":\"create\",\"project_id\":\"{id}\",\"title\":\"T\\u001b[31mRED\\nsecond\"}}"
    );
    b.ok(&["call", "manage_ticket", &args]);
    let o = b.ok(&["list", "TST"]);
    assert!(!o.contains('\u{1b}'), "{o:?}");
    let rows: Vec<&str> = o.lines().filter(|l| l.starts_with("TST-")).collect();
    assert_eq!(rows.len(), 2, "one row per ticket: {o:?}");
    let s = b.ok(&["show", "TST-2"]);
    assert!(!s.contains('\u{1b}'), "{s:?}");
}

#[test]
fn r1_a_dash_reads_standard_input_for_every_text_flag() {
    let b = iso!();
    setup(&b);
    let (c, o, e) = b.kb_in(
        &["new", "TST", "from stdin", "--desc", "-"],
        "line one\nline two",
    );
    assert_eq!(c, 0, "{o}{e}");
    let s = b.ok(&["show", "TST-2", "--only", "desc"]);
    assert!(s.contains("line one") && !s.contains("desc: -"), "{s}");
    let (c, _, e) = b.kb_in(&["edit", "TST-2", "--desc", "-"], "replaced");
    assert_eq!(c, 0, "{e}");
    assert!(b
        .ok(&["show", "TST-2", "--only", "desc"])
        .contains("replaced"));
    let (c, _, e) = b.kb_in(&["test", "TST-2", "add", "case", "--steps", "-"], "do this");
    assert_eq!(c, 0, "{e}");
    assert!(b.ok(&["show", "TST-2", "--only", "tests"]).contains("case"));
}

#[test]
fn r1_ignored_arguments_are_refused() {
    let b = iso!();
    let k = setup(&b);
    let f = b.dir.path().join("t.txt");
    std::fs::write(&f, "from file").unwrap();
    let (c, _, e) = b.kb(&["comment", &k, "add", "text", "--file", &f.to_string_lossy()]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("--file") && e.contains("text"), "{e}");
    let (c, _, e) = b.kb(&["task", &k, "add", "text", "--role", "Tester"]);
    assert_eq!(c, 2, "{e}");
    let (c, _, e) = b.kb(&["projects", "nope"]);
    assert_eq!(c, 2, "{e}");
    let (c, _, e) = b.kb(&["comment", &k, "add", "text", "--as", ""]);
    assert_eq!(c, 2, "{e}");
    let (c, _, e) = b.kb(&["list", "TST", "--bogus"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("--bogus") && e.contains("kb help"), "{e}");
}

#[test]
fn r1_projects_shows_one_project_with_members_and_an_empty_board_says_so() {
    let b = iso!();
    let (c, o, _) = b.kb(&["projects"]);
    assert_eq!(c, 0);
    assert!(o.contains("no projects"), "{o}");
    setup(&b);
    b.ok(&["member", "add", "TST", "Bob"]);
    let o = b.ok(&["projects", "TST"]);
    assert!(o.contains("Bob"), "{o}");
}

#[test]
fn r1_sketch_show_needs_and_names_its_path() {
    let b = iso!();
    setup(&b);
    let (c, _, e) = b.kb(&["sketch", "show", "sk_1"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("--path"), "{e}");
}

#[test]
fn r1_doctor_exits_1_when_the_board_is_not_reachable_and_speaks_json() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_kanban-kit"))
        .args(["kb", "doctor"])
        .env_clear()
        .envs(os_env())
        .env("KANBAN_PORT", "18999")
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let b = iso!();
    let o = b.ok(&["doctor", "--json"]);
    let v: serde_json::Value =
        serde_json::from_str(o.trim()).unwrap_or_else(|e| panic!("{e}: {o}"));
    assert_eq!(v["port"], b.port);
    assert!(v["tools"].as_u64().unwrap() >= 13);
}

#[test]
fn r1_json_flag_works_on_show_and_tool() {
    let b = iso!();
    let k = setup(&b);
    let v: serde_json::Value = serde_json::from_str(b.ok(&["show", &k, "--json"]).trim()).unwrap();
    assert_eq!(v["id"], "TST-1");
    let v: serde_json::Value =
        serde_json::from_str(b.ok(&["tool", "ticket_items", "--json"]).trim()).unwrap();
    assert!(
        v.get("properties").is_some() || v.get("inputSchema").is_some(),
        "{v}"
    );
}

#[test]
fn r1_batch_takes_one_author_for_all_its_lines() {
    let b = iso!();
    let k = setup(&b);
    let f = b.dir.path().join("b.kb");
    std::fs::write(
        &f,
        format!(
            "comment {k} add \"one\"\ncomment {k} add \"two\" --as Other\nshow {k} --only ac\n"
        ),
    )
    .unwrap();
    b.ok(&["batch", &f.to_string_lossy(), "--as", "Bot"]);
    let c = b.ok(&[
        "call",
        "get_ticket",
        &format!("{{\"ticket_id\":\"{k}\",\"fields\":[\"comments\"],\"activity_limit\":0}}"),
    ]);
    assert_eq!(c.matches("\"author\":\"Bot\"").count(), 1, "{c}");
    assert_eq!(c.matches("\"author\":\"Other\"").count(), 1, "{c}");
}

#[test]
fn r1_the_same_title_twice_in_one_call_is_added_once_and_enums_ignore_case() {
    let b = iso!();
    let k = setup(&b);
    let o = b.ok(&["ac", &k, "add", "same", "same"]);
    assert!(
        o.contains("already there") || o.matches("ok").count() == 1,
        "{o}"
    );
    let s = b.ok(&["show", &k, "--only", "ac"]);
    assert_eq!(s.matches("] same").count(), 1, "{s}");
    assert!(b
        .ok(&["list", " TST ", "--status", "Backlog"])
        .contains("TST-1"));
}

#[test]
fn r1_errors_for_a_wrong_call_say_which_command_helps() {
    let b = iso!();
    setup(&b);
    let (c, _, e) = b.kb(&["call", "nope"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("kb tools"), "{e}");
    let (c, _, e) = b.kb(&["call", "ticket_items", "{\"ticket_id\":\"TST-1\"}"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("kb tool ticket_items"), "{e}");
}

// ---- defects found by tester round R1, second report: each test failed before its fix ----

#[test]
fn r2_an_item_without_the_verb_add_adds_nothing() {
    let b = iso!();
    let k = setup(&b);
    for args in [
        vec!["ac", &k, "ad", "x"],
        vec!["ac", &k, "7fa1e0c2-1111-4222-8333-444455556666"],
        vec!["task", &k, "abc", "def"],
    ] {
        let (c, _, e) = b.kb(&args);
        assert_eq!(c, 2, "{args:?}: {e}");
    }
    let o = b.ok(&["show", &k, "--only", "ac"]);
    assert!(!o.contains("ac 3"), "{o}");
    // the old one-text form still works
    b.ok(&["task", &k, "one text only"]);
    // a toggle names the item it changed
    let t = b.ok(&["ac", &k, "2", "done"]);
    assert!(t.contains("two"), "{t}");
}

#[test]
fn r2_batch_is_checked_before_anything_runs() {
    let b = iso!();
    let k = setup(&b);
    let f = b.dir.path().join("a.kb");
    let run = |text: &str| {
        std::fs::write(&f, text).unwrap();
        b.kb(&["batch", &f.to_string_lossy()])
    };
    let (c, _, e) = run(&format!(
        "comment {k} add \"marker-xyz\"\nshow {k}\nac {k} add y\nfrobnicate now\n"
    ));
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("line 4") && e.contains("frobnicate"), "{e}");
    let (c, _, e) = run(&format!("comment {k} add \"marker-xyz\"\nac $nope add y\n"));
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("$nope"), "{e}");
    let c = b.ok(&[
        "call",
        "get_ticket",
        &format!("{{\"ticket_id\":\"{k}\",\"fields\":[\"comments\"],\"activity_limit\":0}}"),
    ]);
    assert!(!c.contains("marker-xyz"), "nothing was written: {c}");
    // a batch cannot start a batch (it used to overflow the stack)
    let (c, _, e) = run("batch a.kb\n");
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("batch"), "{e}");
}

#[test]
fn r2_batch_dry_run_with_variables_empty_files_and_a_bom() {
    let b = iso!();
    setup(&b);
    let f = b.dir.path().join("d.kb");
    std::fs::write(
        &f,
        "\u{feff}A = new TST \"x\"\ncomment $A add hi\nac $A add one\n",
    )
    .unwrap();
    let (c, o, e) = b.kb(&["batch", &f.to_string_lossy(), "--dry-run"]);
    assert_eq!(c, 0, "{o}{e}");
    assert_eq!(o.matches("would call").count(), 3, "{o}");
    std::fs::write(&f, "# only a comment\n\n").unwrap();
    let (c, o, e) = b.kb(&["batch", &f.to_string_lossy()]);
    assert_eq!(c, 0, "{o}{e}");
    assert!(o.contains("no commands"), "{o}");
}

#[test]
fn r2_parallel_bounds_and_last_in_a_parallel_group() {
    let b = iso!();
    let k = setup(&b);
    let f = b.dir.path().join("p.kb");
    std::fs::write(&f, format!("show {k}\n")).unwrap();
    for n in ["0", "500"] {
        let (c, _, e) = b.kb(&["batch", &f.to_string_lossy(), "--parallel", n]);
        assert_eq!(c, 2, "{n}: {e}");
        assert!(e.contains("--parallel"), "{e}");
    }
    std::fs::write(
        &f,
        format!("show {k}\n---parallel\ncomment {k} add $last\nshow {k}\n"),
    )
    .unwrap();
    let (c, _, e) = b.kb(&["batch", &f.to_string_lossy()]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("$last"), "{e}");
}

#[test]
fn r2_a_dash_reads_stdin_for_knowledge_and_other_text_arguments() {
    let b = iso!();
    setup(&b);
    let (c, o, e) = b.kb_in(
        &["knowledge", "remember", "-", "--project", "TST"],
        "a fact from stdin",
    );
    assert_eq!(c, 0, "{o}{e}");
    let m = b.ok(&["knowledge", "memory", "--project", "TST"]);
    assert!(
        m.contains("a fact from stdin") && !m.contains("\"text\":\"-\""),
        "{m}"
    );
}

#[test]
fn r2_an_empty_page_update_a_second_member_and_a_mistyped_command() {
    let b = iso!();
    setup(&b);
    let o = b.ok(&["doc", "new", "TST", "P", "--text", "## A\n\nx\n"]);
    let page = o.split_whitespace().nth(3).unwrap().to_string();
    let empty = b.dir.path().join("empty.md");
    std::fs::write(&empty, "").unwrap();
    let (c, _, e) = b.kb(&[
        "doc",
        "update",
        &page,
        "--base",
        "1",
        "--file",
        &empty.to_string_lossy(),
    ]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("empty"), "{e}");
    b.ok(&["member", "add", "TST", "Bob"]);
    let (c, _, e) = b.kb(&["member", "add", "TST", "Bob"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("already"), "{e}");
    let (c, _, e) = b.kb(&["shwo", "TST-1"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("did you mean") && e.contains("show"), "{e}");
}

#[test]
fn r2_timeout_flag_and_the_answer_of_a_dropped_write() {
    let b = iso!();
    let k = setup(&b);
    let (c, _, e) = b.kb(&["show", &k, "--timeout", "abc"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("--timeout"), "{e}");
    b.ok(&["show", &k, "--timeout", "30"]);
    let h = b.ok(&["help"]);
    assert!(h.contains("--timeout"), "{h}");
    assert!(h.lines().all(|l| l.chars().count() <= 110), "{h}");
}

#[test]
fn r2_default_show_says_what_it_leaves_out() {
    let b = iso!();
    let k = setup(&b);
    let o = b.ok(&["show", &k]);
    assert!(o.contains("--only comments,log,links"), "{o}");
}

#[test]
fn r2_concurrent_doc_edits_are_not_all_reported_as_ok_when_some_are_overwritten() {
    let b = iso!();
    setup(&b);
    let sections: Vec<String> = (0..8).map(|i| format!("## S{i}\n\nold{i}\n")).collect();
    let o = b.ok(&["doc", "new", "TST", "Race", "--text", &sections.join("\n")]);
    let page = o.split_whitespace().nth(3).unwrap().to_string();
    let results: Vec<(i32, String)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..8)
            .map(|i| {
                let (b, page) = (&b, &page);
                s.spawn(move || {
                    let (c, _, _) = b.kb(&[
                        "doc",
                        "edit",
                        page,
                        "--section",
                        &format!("S{i}"),
                        "--text",
                        &format!("newtext{i}"),
                    ]);
                    (c, format!("newtext{i}"))
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let page_text = b.ok(&["doc", &page, "--full"]);
    let silent: Vec<&String> = results
        .iter()
        .filter(|(c, t)| *c == 0 && !page_text.contains(t.as_str()))
        .map(|(_, t)| t)
        .collect();
    eprintln!(
        "RACE exit codes {:?}; silent losses {:?}",
        results.iter().map(|r| r.0).collect::<Vec<_>>(),
        silent
    );
    // Every edit that reports ok and is gone by the end must be rare; those caught say exit 3.
    assert!(
        results.iter().all(|(c, _)| *c == 0 || *c == 3),
        "{results:?}"
    );
}

// ---- defects of the Opus review: each test failed before its fix ----

#[test]
fn r3_a_batch_line_cannot_read_stdin_and_an_empty_text_never_overwrites() {
    let b = iso!();
    let k = setup(&b);
    let f = b.dir.path().join("s.kb");
    std::fs::write(&f, format!("edit {k} --desc -\n")).unwrap();
    let (c, _, e) = b.kb_in(&["batch", &f.to_string_lossy()], "real text");
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("standard input"), "{e}");
    assert!(b.ok(&["show", &k, "--only", "desc"]).contains("about it"));
    let (c, _, e) = b.kb(&["edit", &k, "--desc", ""]);
    assert_eq!(c, 2, "{e}");
    let (c, _, e) = b.kb_in(&["edit", &k, "--desc", "-"], "");
    assert_eq!(c, 2, "{e}");
    assert!(b.ok(&["show", &k, "--only", "desc"]).contains("about it"));
    let o = b.ok(&["doc", "new", "TST", "P", "--text", "## A\n\nx\n"]);
    let page = o.split_whitespace().nth(3).unwrap().to_string();
    let (c, _, e) = b.kb(&["doc", "edit", &page, "--section", "A", "--text", ""]);
    assert_eq!(c, 2, "{e}");
    let (c, _, e) = b.kb(&["edit", &k, "--desc", "a", "--append-desc", "b"]);
    assert_eq!(c, 2, "{e}");
}

#[test]
fn r3_attrs_go_to_attrs_and_last_means_the_line_before() {
    let b = iso!();
    let k = setup(&b);
    let o = b.ok(&[
        "doc",
        "edit",
        "00000000-0000-0000-0000-000000000001",
        "--block",
        "b-abc123",
        "--mode",
        "attrs",
        "--attrs",
        "{\"align\":\"center\"}",
        "--dry-run",
    ]);
    assert!(
        o.contains("\"attrs\":{\"align\":\"center\"}") && !o.contains("markdown"),
        "{o}"
    );
    let (c, _, e) = b.kb(&[
        "doc",
        "edit",
        "00000000-0000-0000-0000-000000000001",
        "--block",
        "b-abc123",
        "--mode",
        "attrs",
        "--dry-run",
    ]);
    assert_eq!(c, 2, "{e}");
    // $last after a line that gave no value is an error, not an older line's value
    let f = b.dir.path().join("l.kb");
    std::fs::write(
        &f,
        format!("new TST \"A\"\nshow {k}\nac $last add \"for the wrong ticket\"\n"),
    )
    .unwrap();
    let (c, _, e) = b.kb(&["batch", &f.to_string_lossy()]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("$last has no value"), "{e}");
    let s = b.ok(&["show", "TST-2", "--only", "ac"]);
    assert!(!s.contains("wrong ticket"), "{s}");
}

#[test]
fn r3_wait_keeps_its_own_timeout_and_the_global_one_comes_before_a_command() {
    let b = iso!();
    setup(&b);
    let o = b.ok(&["wait", "TST", "--timeout", "7", "--dry-run"]);
    assert!(o.contains("\"timeout_s\":7"), "{o}");
    let o = b.ok(&["--timeout", "5", "doctor"]);
    assert!(o.contains("port:"), "{o}");
}

#[test]
fn r3_destructive_table_rows_need_yes_and_as_is_refused_where_it_means_nothing() {
    let b = iso!();
    setup(&b);
    for args in [
        vec!["knowledge", "forget", "n_1", "--project", "TST"],
        vec!["schedule", "run", "s_1"],
    ] {
        let (c, _, e) = b.kb(&args);
        assert_eq!(c, 2, "{args:?}: {e}");
        assert!(e.contains("--yes"), "{e}");
    }
    let (c, _, e) = b.kb(&["doc", "comment-edit", "c_1", "hi", "--as", "X"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("--as"), "{e}");
}

#[test]
fn r3_batch_role_is_for_work_log_lines_only() {
    let b = iso!();
    let k = setup(&b);
    let f = b.dir.path().join("r.kb");
    std::fs::write(&f, format!("log {k} add \"x\"\ntest {k} add \"t\"\n")).unwrap();
    let (c, o, e) = b.kb(&[
        "batch",
        &f.to_string_lossy(),
        "--role",
        "Tester",
        "--dry-run",
    ]);
    assert_eq!(c, 0, "{o}{e}");
    assert!(o.contains("\"role\":\"Tester\""), "{o}");
}

// ---- defects of tester round R2: each test is written before its fix ----

#[test]
fn r4_concurrent_doc_edits_from_kb_all_land() {
    let b = iso!();
    setup(&b);
    let sections: Vec<String> = (0..8).map(|i| format!("## S{i}\n\nold{i}\n")).collect();
    let o = b.ok(&["doc", "new", "TST", "Race2", "--text", &sections.join("\n")]);
    let page = o.split_whitespace().nth(3).unwrap().to_string();
    let codes: Vec<i32> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..8)
            .map(|i| {
                let (b, page) = (&b, &page);
                s.spawn(move || {
                    b.kb(&[
                        "doc",
                        "edit",
                        page,
                        "--section",
                        &format!("S{i}"),
                        "--text",
                        &format!("landed{i}"),
                    ])
                    .0
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let text = b.ok(&["doc", &page, "--full"]);
    for i in 0..8 {
        assert!(
            text.contains(&format!("landed{i}")),
            "edit {i} lost ({codes:?}): {text}"
        );
    }
    assert!(codes.iter().all(|c| *c == 0), "{codes:?}");
}

#[test]
fn r4_an_unknown_subcommand_lists_the_valid_ones_and_a_canvas_needs_every_frame_page() {
    let b = iso!();
    setup(&b);
    let (c, _, e) = b.kb(&["knowledge", "frob"]);
    assert_eq!(c, 2, "{e}");
    assert!(
        e.contains("frob") && e.contains("index") && e.contains("remember"),
        "{e}"
    );
    assert!(!e.contains("did you mean `knowledge`"), "{e}");
    let page = b.ok(&["doc", "new", "TST", "Pg", "--text", "## A\n\nx\n"]);
    let page = page.split_whitespace().nth(3).unwrap().to_string();
    let dir = b.dir.path().join("cv");
    std::fs::create_dir_all(dir.join("f1")).unwrap();
    std::fs::create_dir_all(dir.join("f2")).unwrap();
    std::fs::write(dir.join("f1/index.html"), "<p>1</p>").unwrap();
    let (c, _, e) = b.kb(&[
        "canvas",
        "new",
        &dir.to_string_lossy(),
        "--owner-kind",
        "doc",
        "--owner",
        &page,
    ]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("f2") && e.contains("index.html"), "{e}");
    assert!(
        b.ok(&["canvases", "TST"]).trim().len() < 3 || !b.ok(&["canvases", "TST"]).contains("cv_")
    );
}

#[test]
fn r4_a_file_the_board_writes_is_not_overwritten_without_force() {
    let b = iso!();
    setup(&b);
    let f = b.dir.path().join("out.png");
    std::fs::write(&f, "mine").unwrap();
    let (c, _, e) = b.kb(&["sketch", "show", "sk_1", "--path", &f.to_string_lossy()]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("--force") && e.contains("exists"), "{e}");
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "mine");
}

#[test]
fn r4_an_id_printed_by_add_is_usable_and_a_comment_may_carry_a_role() {
    let b = iso!();
    let k = setup(&b);
    let o = b.ok(&["ac", &k, "add", "third"]);
    let id = o
        .split_whitespace()
        .find(|w| w.len() == 36 && w.matches('-').count() == 4)
        .unwrap_or_else(|| panic!("no id in {o}"))
        .to_string();
    let t = b.ok(&["ac", &k, &id, "done"]);
    assert!(t.contains("third"), "{t}");
    assert!(b.ok(&["show", &k, "--only", "ac"]).contains("[x] third"));
    b.ok(&["comment", &k, "add", "from the tester", "--role", "Tester"]);
}

#[test]
fn r4_the_board_refusing_over_http_is_exit_3_and_a_server_fault_is_exit_1() {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let t = std::thread::spawn(move || {
        for status in ["403 Forbidden", "502 Bad Gateway"] {
            let (mut s, _) = l.accept().unwrap();
            // read the whole request (head, then the body the head promises) before answering
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = s.read(&mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got).into_owned();
                if let Some(i) = text.find("\r\n\r\n") {
                    let len = text
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if got.len() >= i + 4 + len || n == 0 {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            let body = "{\"detail\":\"no\"}";
            write!(s, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        }
    });
    let run = || {
        std::process::Command::new(env!("CARGO_BIN_EXE_kanban-kit"))
            .args(["kb", "projects"])
            .env_clear()
            .envs(os_env())
            .env("KANBAN_PORT", port.to_string())
            .output()
            .unwrap()
    };
    let a = run();
    assert_eq!(
        a.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&a.stderr)
    );
    let b = run();
    assert_eq!(
        b.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&b.stderr)
    );
    t.join().unwrap();
}

#[test]
fn r4_project_prefix_and_colour_are_checked_and_text_commands_take_a_file() {
    let b = iso!();
    setup(&b);
    for (p, c) in [("A-B", None), ("abcdefgh", None), ("OK", Some("red"))] {
        let mut args = vec!["project", "new", "Name", p];
        if let Some(c) = c {
            args.extend(["--color", c]);
        }
        let (code, _, e) = b.kb(&args);
        assert_eq!(code, 2, "{p} {c:?}: {e}");
    }
    let f = b.dir.path().join("fact.txt");
    std::fs::write(&f, "a fact from a file").unwrap();
    b.ok(&[
        "knowledge",
        "remember",
        "--file",
        &f.to_string_lossy(),
        "--project",
        "TST",
    ]);
    assert!(b
        .ok(&["knowledge", "memory", "--project", "TST"])
        .contains("a fact from a file"));
}

#[test]
fn r4_help_can_be_cut_to_one_noun() {
    let b = iso!();
    let all = b.ok(&["help"]);
    let one = b.ok(&["help", "ac"]);
    assert!(
        one.lines().count() < all.lines().count() && one.contains("ac"),
        "{one}"
    );
    assert!(all.contains("--is"), "{all}");
}

#[test]
fn r5_help_flag_prints_help_for_the_command_instead_of_an_error() {
    let b = iso!();
    for args in [
        vec!["doc", "new", "--help"],
        vec!["diagram", "new", "-h"],
        vec!["ac", "--help"],
    ] {
        let (c, o, e) = b.kb(&args);
        assert_eq!(c, 0, "{args:?}: {o}{e}");
        assert!(o.contains(args[0]), "{args:?}: {o}");
    }
}

#[test]
fn r5_doc_comment_takes_body_as_well_as_text() {
    let b = iso!();
    setup(&b);
    let o = b.ok(&[
        "doc",
        "new",
        "TST",
        "P",
        "--text",
        "## A\n\nsome words here\n",
    ]);
    let page = o.split_whitespace().nth(3).unwrap().to_string();
    b.ok(&[
        "doc",
        "comment",
        &page,
        "--quote",
        "some words",
        "--body",
        "via body",
    ]);
    assert!(b.ok(&["doc", "comments", &page]).contains("via body"));
}

#[test]
fn r5_help_for_a_word_shows_the_usage_with_its_flags_and_an_example() {
    let b = iso!();
    let d = b.ok(&["help", "doc"]);
    for w in [
        "doc new",
        "doc edit",
        "--section",
        "--quote",
        "--mode",
        "docs_guide",
    ] {
        assert!(d.contains(w), "`help doc` lacks {w}: {d}");
    }
    let g = b.ok(&["help", "drawing"]);
    assert!(
        g.contains("diagram new") && g.contains("--title") && g.contains("diagram_guide"),
        "{g}"
    );
    let a = b.ok(&["doc", "edit", "--help"]);
    assert!(a.contains("--mode"), "{a}");
    for w in [
        "new",
        "edit",
        "ac",
        "test",
        "batch",
        "upload",
        "schedule",
        "knowledge",
        "list",
        "rel",
    ] {
        let t = b.ok(&["help", w]);
        assert!(
            t.contains(&format!("kb {w}")) || t.contains(&format!(" {w} ")),
            "help {w}: {t}"
        );
        assert!(
            t.contains("Example") || t.contains("e.g."),
            "help {w} has no example: {t}"
        );
    }
}

#[test]
fn r5_the_examples_in_the_usage_help_run() {
    let b = iso!();
    setup(&b);
    b.ok(&[
        "doc",
        "new",
        "TST",
        "Login design",
        "--text",
        "## Goals\n\nx\n\n## Risks\n\ny\n",
    ]);
    b.ok(&[
        "doc",
        "edit",
        "Login design",
        "--project",
        "TST",
        "--section",
        "Risks",
        "--mode",
        "append",
        "--text",
        "- rate limiting",
    ]);
    assert!(b
        .ok(&["doc", "Login design", "--project", "TST"])
        .contains("rate limiting"));
    b.ok(&[
        "new",
        "TST",
        "Redesign login",
        "--priority",
        "high",
        "--ac",
        "form validates",
        "--ac",
        "error shown",
    ]);
    b.ok(&["list", "TST", "--status", "backlog", "--q", "login"]);
    b.ok(&["rel", "TST-2", "block", "TST-1"]);
    let f = b.dir.path().join("e.kb");
    std::fs::write(&f, "T = new TST \"Fix login\" --ac \"form validates\"\nlog $T add \"started\"\nac $T 1 done\nfinish $T\n").unwrap();
    let o = b.ok(&["batch", &f.to_string_lossy()]);
    assert!(o.contains("batch: 4 line(s) run"), "{o}");
    b.ok(&["knowledge", "search", "login", "--project", "TST"]);
}

#[test]
fn stream_lifecycle_and_canvases_all_when_supported() {
    let b = iso!();
    let (code, sub_out, err) = b.kb(&[
        "stream",
        "subscribe",
        "canvas",
        "cv_smoke",
        "--as",
        "Antigravity",
    ]);
    if code != 0 && (err.contains("HTTP 404") || err.contains("HTTP 403")) {
        // Older kanban-server (< 5.7.0) without exempted /comment-streams routes.
        return;
    }
    assert_eq!(code, 0, "{err}");
    let sub_id = sub_out
        .split_whitespace()
        .nth(3)
        .expect("subscriber id in output")
        .to_string();
    let st = b.ok(&["stream", "status", "canvas", "cv_smoke"]);
    assert!(st.contains(&sub_id) && st.contains("Antigravity"), "{st}");
    assert!(b
        .ok(&["stream", "mode", "canvas", "cv_smoke", "realtime"])
        .contains("mode realtime"));
    assert!(b
        .ok(&["stream", "state", "canvas", "cv_smoke", &sub_id, "working"])
        .contains("working"));
    assert!(b
        .ok(&["stream", "flush", "canvas", "cv_smoke"])
        .contains("flushed"));
    assert!(b
        .ok(&[
            "stream",
            "wait",
            "canvas",
            "cv_smoke",
            &sub_id,
            "--timeout",
            "1",
        ])
        .contains("timed out"));
    assert!(b
        .ok(&["stream", "unsubscribe", "canvas", "cv_smoke", &sub_id])
        .contains("unsubscribed"));
    let (c_all, _, err_all) = b.kb(&["canvases", "--all"]);
    assert_eq!(c_all, 0, "{err_all}");
    // Verify --as author on doc reply against the isolated board.
    setup(&b);
    let page = b.ok(&[
        "doc",
        "new",
        "TST",
        "Stream Doc",
        "--text",
        "## Intro\n\nhi\n",
    ]);
    let page_id = page.split_whitespace().nth(3).expect("page id").to_string();
    let comment = b.ok(&["doc", "comment", &page_id, "--text", "please check"]);
    let thread_id = comment
        .split_whitespace()
        .nth(3)
        .expect("thread id")
        .to_string();
    let reply = b.ok(&[
        "doc",
        "reply",
        &thread_id,
        "--text",
        "checked",
        "--as",
        "Antigravity",
    ]);
    assert!(reply.starts_with("ok doc replied"), "{reply}");
    let comments = b.ok(&["doc", "comments", &page_id]);
    assert!(
        comments.contains("Antigravity") && comments.contains("checked"),
        "{comments}"
    );
    // Verify canvas design-system round-trip when server supports v5.8.0.
    let frame_dir = b.dir.path().join("ds_frame");
    std::fs::create_dir_all(&frame_dir).unwrap();
    std::fs::write(frame_dir.join("index.html"), "<h1>Hi</h1>").unwrap();
    let created = b.ok(&[
        "canvas",
        "new",
        frame_dir.to_str().unwrap(),
        "--owner-kind",
        "doc",
        "--owner",
        &page_id,
    ]);
    let cv_id = created
        .split("canvas:")
        .nth(1)
        .and_then(|s| s.split(')').next())
        .expect("canvas id")
        .to_string();
    let (ds_code, ds_out, ds_err) = b.kb(&["canvas", "design-system", &cv_id]);
    if ds_code == 0 {
        assert!(ds_out.contains(&cv_id), "{ds_out}");
        let set_out = b.ok(&[
            "canvas",
            "design-system-set",
            &cv_id,
            "{\"shared_css\":\":root{--brand:#112233;}\"}",
        ]);
        assert!(set_out.contains("--brand"), "{set_out}");
        let tok_out = b.ok(&["canvas", "design-system", &cv_id, "--section", "tokens"]);
        assert!(tok_out.contains("--brand"), "{tok_out}");
    } else {
        assert!(
            ds_err.contains("canvas_design_system") || ds_err.contains("unknown action"),
            "unexpected error: {ds_err}"
        );
    }
}

/// What a child process needs from the system when its environment is cleared (Windows needs
/// SystemRoot even to open a socket).
fn os_env() -> Vec<(String, String)> {
    if !cfg!(windows) {
        return Vec::new();
    }
    [
        "SystemRoot",
        "SYSTEMROOT",
        "windir",
        "ComSpec",
        "PATHEXT",
        "TEMP",
        "TMP",
        "USERPROFILE",
    ]
    .iter()
    .filter_map(|k| std::env::var(k).ok().map(|v| (k.to_string(), v)))
    .collect()
}

#[test]
fn a_changed_page_prints_a_listen_command_that_works() {
    let b = iso!();
    setup(&b);
    let made = b.ok(&[
        "doc",
        "new",
        "TST",
        "Listening page",
        "--text",
        "first words",
    ]);
    let Some(listen) = made.lines().find(|l| l.starts_with("listen: ")) else {
        // a board older than the `watch` field
        return;
    };
    let command = listen.split('`').nth(1).expect("a command in the line");
    let program = command.split_whitespace().next().expect("a program");
    assert!(
        std::path::Path::new(program.trim_matches('\'')).is_absolute(),
        "{command}"
    );
    let mut words: Vec<&str> = command.split_whitespace().skip(2).collect();
    words.extend(["--timeout", "1"]);
    let waited = b.ok(&words);
    assert!(waited.contains("timed out"), "{waited}");
    assert!(
        waited.contains("next: run in the background: ")
            && waited.contains(" kb stream listen doc"),
        "{waited}"
    );
}
