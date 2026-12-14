//! The Jobs and Inbox tabs and the setup rows of the Bundles tab, driven through `App` and a
//! `TestBackend` in a sandbox HOME. Nothing here touches the real ~/.claude.
mod common;
use common::*;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use kit_cli::tui::{App, Mode};
use kit_core::inbox::{self, Evidence, NewItem};
use kit_core::install::Op;
use kit_core::jobrun::{self, RunRecord};
use kit_core::setup::{SetupDef, SetupInstall};
use kit_core::{Engine, Env, Scope};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::Terminal;
use serde_json::json;
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

fn key(c: KeyCode) -> KeyEvent {
    KeyEvent::new(c, KeyModifiers::NONE)
}
fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        app.on_key(key(KeyCode::Char(c)));
    }
}
fn render(app: &mut App, w: u16, h: u16) -> Buffer {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    t.backend().buffer().clone()
}
fn text(b: &Buffer) -> String {
    let w = b.area.width as usize;
    b.content()
        .chunks(w)
        .map(|r| {
            r.iter()
                .map(|c| c.symbol())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn tab_to(app: &mut App, tab: usize) {
    while app.tab != tab {
        app.on_key(key(KeyCode::Tab));
    }
}

struct T {
    sb: Sb,
    env: Env,
}

fn t() -> T {
    let sb = Sb::new();
    for a in [
        ["config", "user.email", "t@t"],
        ["config", "user.name", "t"],
    ] {
        std::process::Command::new("git")
            .arg("-C")
            .arg(sb.proj())
            .args(a)
            .status()
            .unwrap();
    }
    std::process::Command::new("git")
        .arg("-C")
        .arg(sb.proj())
        .args(["commit", "-q", "--allow-empty", "-m", "init"])
        .status()
        .unwrap();
    let env = Env::new(sb.home(), &sb.proj());
    T { sb, env }
}

impl T {
    fn app(&self) -> App {
        App::new(Engine::new(self.env.clone()), Scope::User)
    }
    fn install(&self, v: serde_json::Value) {
        let def = SetupDef::parse(&v.to_string()).unwrap();
        Engine::new(self.env.clone())
            .apply_ops(&[Op::SetupInstall(SetupInstall {
                def,
                binary: PathBuf::from("/opt/kit/kanban-kit"),
                allow_tracked_hook: false,
                replace: false,
            })])
            .unwrap();
    }
    fn job_setup(&self) {
        let repo = self.sb.proj_key();
        self.install(json!({"id":"docs-sync","version":"1","description":"convert changed docs","artifacts":[
            {"kind":"exclude","line":"/.kk/"},
            {"kind":"git-hook","event":"post-commit"},
            {"kind":"job","job":{"id":"docs-sync","enabled":false,"trigger":{"type":"git","event":"post-commit","repo":repo},
              "work":{"preset":"docs","repo":repo,"command":"kakemono convert {input} -o {output}","output_dir":".kk/converted"}}},
            {"kind":"job","job":{"id":"daily-learn","enabled":false,"trigger":{"type":"manual"},
              "work":{"preset":"learner","stage1_model":"haiku","stage2_model":"sonnet","window_days":7,"finished_hours":6,"max_proposals":5}}}
        ]}));
    }
    fn item(&self, text: &str, category: &str) -> u64 {
        inbox::add(
            &self.env,
            vec![NewItem {
                kind: "add".into(),
                category: category.into(),
                text: text.into(),
                why: "told twice".into(),
                block: None,
                area: None,
                evidence: vec![Evidence {
                    session: "abc-1".into(),
                    turn: 4,
                    quote: "Đừng đổi tên file, chỉ sửa nội dung".into(),
                }],
                job: "daily-learn".into(),
            }],
        )
        .unwrap()[0]
    }
}

#[test]
fn jobs_tab_lists_jobs_and_a_staged_switch_is_written_only_after_y() {
    let t = t();
    t.job_setup();
    let mut app = t.app();
    tab_to(&mut app, 8);
    let s = text(&render(&mut app, 110, 30));
    assert!(
        s.contains("daily-learn") && s.contains("docs-sync") && s.contains("never run"),
        "{s}"
    );
    assert!(s.contains("Jobs") && s.contains("Inbox"), "{s}");
    let job_file = t.sb.home().join(".claude/kanban-kit/jobs/daily-learn.json");
    let before = fs::read_to_string(&job_file).unwrap();
    press(&mut app, " ");
    assert_eq!(app.pending_count(), 1);
    assert_eq!(
        fs::read_to_string(&job_file).unwrap(),
        before,
        "nothing is written when staging"
    );
    assert!(text(&render(&mut app, 110, 30)).contains("[+]"));
    press(&mut app, "w");
    let prev = text(&render(&mut app, 110, 30));
    assert!(
        prev.contains("-  \"enabled\": false") && prev.contains("+  \"enabled\": true"),
        "{prev}"
    );
    assert_eq!(
        fs::read_to_string(&job_file).unwrap(),
        before,
        "preview writes nothing"
    );
    // Esc cancels
    app.on_key(key(KeyCode::Esc));
    assert!(matches!(app.mode, Mode::List));
    assert_eq!(fs::read_to_string(&job_file).unwrap(), before);
    press(&mut app, "wy");
    assert!(fs::read_to_string(&job_file)
        .unwrap()
        .contains("\"enabled\": true"));
    assert_eq!(app.pending_count(), 0);
}

#[test]
fn run_now_shows_what_it_reads_and_starts_a_background_run_only_after_y() {
    let t = t();
    t.job_setup();
    let mut app = t.app();
    let started: Rc<RefCell<Vec<Vec<String>>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = started.clone();
    app.auto.spawn = Box::new(move |a: &[String]| sink.borrow_mut().push(a.to_vec()));
    tab_to(&mut app, 8);
    // jobs are sorted by id: daily-learn first
    press(&mut app, "r");
    press(&mut app, "w");
    let prev = text(&render(&mut app, 110, 30));
    assert!(
        prev.contains("start in the background now: kanban-kit jobs run daily-learn --yes"),
        "{prev}"
    );
    assert!(
        prev.contains("rough price") && prev.contains("caps"),
        "{prev}"
    );
    assert!(
        started.borrow().is_empty(),
        "nothing started by the preview"
    );
    press(&mut app, "y");
    assert_eq!(started.borrow().len(), 1);
    assert_eq!(started.borrow()[0], ["jobs", "run", "daily-learn", "--yes"]);
    let m = text(&render(&mut app, 110, 30));
    assert!(m.contains("Started in the background"), "{m}");
}

#[test]
fn enter_opens_the_history_and_the_tab_notices_a_new_run() {
    let t = t();
    t.job_setup();
    let mut r = RunRecord::begin("daily-learn", "manual");
    r.cost_usd = 0.0123;
    r.warnings
        .push("s1: record types the kit does not know were skipped: foo".into());
    r.finish("ok", "2 session(s) read, 3 proposal(s)");
    jobrun::append_run(&t.env, &r).unwrap();
    let mut app = t.app();
    tab_to(&mut app, 8);
    let s = text(&render(&mut app, 110, 30));
    assert!(s.contains("ok just now"), "{s}");
    app.on_key(key(KeyCode::Enter));
    let h = text(&render(&mut app, 110, 30));
    assert!(
        h.contains("History: daily-learn")
            && h.contains("$0.0123")
            && h.contains("2 session(s) read")
            && h.contains("warning:"),
        "{h}"
    );
    app.on_key(key(KeyCode::Char('x')));
    assert!(matches!(app.mode, Mode::List));
    // a run that finishes while the tab is open shows up after a tick
    let mut r2 = RunRecord::begin("daily-learn", "tick");
    r2.finish("failed", "billing: credit balance too low");
    jobrun::append_run(&t.env, &r2).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1000));
    assert!(app.auto_tick(), "the tick sees the new run");
    assert!(text(&render(&mut app, 110, 30)).contains("failed just now"));
}

#[test]
fn inbox_shows_quote_and_turn_and_approve_writes_after_the_diff() {
    let t = t();
    let id = t.item(
        "Never rename files; change only their content.",
        "personal-project",
    );
    let mut app = t.app();
    tab_to(&mut app, 9);
    let s = text(&render(&mut app, 110, 30));
    assert!(
        s.contains("1 waiting") && s.contains("Never rename files"),
        "{s}"
    );
    assert!(
        s.contains("session abc-1, turn 4") && s.contains("Đừng đổi tên file"),
        "{s}"
    );
    assert!(s.contains("CLAUDE.local.md"), "destination shown: {s}");
    press(&mut app, " ");
    assert_eq!(app.pending_count(), 1);
    assert!(!t.sb.proj().join("CLAUDE.local.md").exists());
    press(&mut app, "w");
    let prev = text(&render(&mut app, 110, 30));
    assert!(
        prev.contains("+Never rename files; change only their content."),
        "{prev}"
    );
    assert!(
        prev.contains("/CLAUDE.local.md"),
        "the exclude line is part of the diff: {prev}"
    );
    assert!(!t.sb.proj().join("CLAUDE.local.md").exists());
    press(&mut app, "y");
    let local = fs::read_to_string(t.sb.proj().join("CLAUDE.local.md")).unwrap();
    assert!(local.contains("Never rename files; change only their content."));
    assert_eq!(inbox::get(&t.env, id).unwrap().status, "applied");
    assert!(text(&render(&mut app, 110, 30)).contains("Saved"));
}

#[test]
fn inbox_reject_edit_done_and_suggestion_errors() {
    let t = t();
    let a = t.item("Use pnpm.", "personal-project");
    let b = t.item("Team rule for everyone.", "team-wide");
    let c = t.item("Another.", "personal-project");
    let mut app = t.app();
    tab_to(&mut app, 9);
    render(&mut app, 110, 30);
    // a suggestion cannot be approved: a message, nothing staged
    press(&mut app, "j");
    press(&mut app, " ");
    assert_eq!(app.pending_count(), 0);
    let m = text(&render(&mut app, 110, 30));
    assert!(
        m.contains("suggestion") && m.contains("does not write it"),
        "{m}"
    );
    app.on_key(key(KeyCode::Esc));
    // edit: the main loop takes the request, the edit is applied
    press(&mut app, "k");
    press(&mut app, "e");
    let req = app.auto.editor.take().expect("editor request");
    assert_eq!(req, (a, "Use pnpm.".to_string()));
    app.apply_edit(a, "Use pnpm, never npm.");
    assert_eq!(inbox::get(&t.env, a).unwrap().text, "Use pnpm, never npm.");
    app.on_key(key(KeyCode::Esc));
    // reject the third, mark the second done
    press(&mut app, "jj");
    press(&mut app, "x");
    press(&mut app, "k");
    press(&mut app, "D");
    assert_eq!(app.pending_count(), 2);
    press(&mut app, "w");
    let prev = text(&render(&mut app, 110, 30));
    assert!(
        prev.contains("reject proposal #3") && prev.contains("mark proposal #2 done"),
        "{prev}"
    );
    assert_eq!(
        inbox::get(&t.env, c).unwrap().status,
        "pending",
        "preview changes nothing"
    );
    press(&mut app, "y");
    assert_eq!(inbox::get(&t.env, c).unwrap().status, "rejected");
    assert_eq!(inbox::get(&t.env, b).unwrap().status, "done");
    assert!(!t.sb.proj().join("CLAUDE.local.md").exists());
}

#[test]
fn an_outdated_proposal_is_marked_and_the_error_is_shown_in_the_popup() {
    let t = t();
    let id = t.item("Be brief.", "personal-project");
    // approve once through the engine, then propose a replace of a block that is not there
    inbox::add(
        &t.env,
        vec![NewItem {
            kind: "replace".into(),
            category: "personal-project".into(),
            text: "Be very brief.".into(),
            why: "".into(),
            block: Some("item-99".into()),
            area: None,
            evidence: vec![Evidence {
                session: "s".into(),
                turn: 1,
                quote: "q".into(),
            }],
            job: "daily-learn".into(),
        }],
    )
    .unwrap();
    let _ = id;
    let mut app = t.app();
    tab_to(&mut app, 9);
    render(&mut app, 110, 30);
    press(&mut app, "j");
    press(&mut app, " ");
    press(&mut app, "w");
    let s = text(&render(&mut app, 110, 30));
    assert!(s.contains("Error") && s.contains("is outdated"), "{s}");
    assert_eq!(inbox::get(&t.env, 2).unwrap().status, "outdated");
}

#[test]
fn setups_are_rows_of_the_bundles_tab_and_removal_is_staged_then_previewed() {
    let t = t();
    t.job_setup();
    let hook = t.sb.proj().join(".git/hooks/post-commit");
    assert!(fs::read_to_string(&hook)
        .unwrap()
        .contains("kanban-kit:begin setup=docs-sync"));
    let mut app = t.app();
    tab_to(&mut app, 7);
    // move to the setup row (after the bundles) and stage the removal
    for _ in 0..40 {
        app.on_key(key(KeyCode::Down));
    }
    let s = text(&render(&mut app, 110, 30));
    assert!(
        s.contains("docs-sync") && s.contains("setup, 4 artifacts"),
        "{s}"
    );
    assert!(
        s.contains("setup docs-sync") && s.contains("git hook post-commit"),
        "detail lists the hook line: {s}"
    );
    press(&mut app, " ");
    assert_eq!(app.pending_count(), 1);
    assert!(text(&render(&mut app, 110, 30)).contains("-> remove"));
    assert!(
        fs::read_to_string(&hook)
            .unwrap()
            .contains("kanban-kit:begin"),
        "staging writes nothing"
    );
    press(&mut app, "w");
    // tall enough for the whole diff: the job files come before the hook in the preview, and how
    // many lines they take depends on the length of the temp paths
    let prev = text(&render(&mut app, 110, 120));
    assert!(
        prev.contains("-# kanban-kit:begin setup=docs-sync hook=post-commit")
            || prev.contains("kanban-kit:begin setup=docs-sync"),
        "{prev}"
    );
    press(&mut app, "n");
    assert!(fs::read_to_string(&hook)
        .unwrap()
        .contains("kanban-kit:begin"));
    press(&mut app, "wy");
    assert!(!hook.exists(), "the hook file the kit made is gone");
    assert!(t.env.manifest().exists());
    assert!(kit_core::setup::read_records(&t.env).unwrap().is_empty());
}

#[test]
fn update_prompt_stages_an_update_from_a_file_and_a_bad_path_is_refused() {
    let t = t();
    t.job_setup();
    let mut app = t.app();
    tab_to(&mut app, 7);
    for _ in 0..40 {
        app.on_key(key(KeyCode::Down));
    }
    press(&mut app, "U");
    assert!(matches!(app.mode, Mode::SetupFile(_)));
    let s = text(&render(&mut app, 110, 30));
    assert!(s.contains("Path of a setup file"), "{s}");
    press(&mut app, "/no/such/file.json");
    app.on_key(key(KeyCode::Enter));
    let m = text(&render(&mut app, 110, 30));
    assert!(m.contains("not staged"), "{m}");
    app.on_key(key(KeyCode::Esc));
    assert_eq!(app.pending_count(), 0);
    press(&mut app, "U");
    app.on_key(key(KeyCode::Esc));
    assert!(matches!(app.mode, Mode::List) && app.pending_count() == 0);
}

#[test]
fn every_new_screen_fits_80x24_and_110x30_and_the_help_lists_the_keys() {
    let t = t();
    t.job_setup();
    t.item(
        "Never rename files; change only their content.",
        "personal-project",
    );
    let mut app = t.app();
    for (w, h) in [(80u16, 24u16), (110, 30), (60, 16)] {
        for tab in [7usize, 8, 9] {
            let mut a = t.app();
            tab_to(&mut a, tab);
            let b = render(&mut a, w, h);
            for line in text(&b).lines() {
                assert!(line.chars().count() <= w as usize);
            }
            if w >= 80 {
                assert!(
                    text(&b).contains("Inbox"),
                    "the last tab is visible at {w}x{h}\n{}",
                    text(&b)
                );
            }
        }
    }
    press(&mut app, "?");
    let help = text(&render(&mut app, 100, 40));
    for k in [
        "Jobs: space on/off, r run now",
        "Inbox: space or a approve, x reject, e edit",
        "I install a setup file; setup row: space removes",
    ] {
        assert!(help.contains(k), "{k}\n{help}");
    }
    // the footer shows the keys of the tab
    let mut a = t.app();
    tab_to(&mut a, 8);
    let f = text(&render(&mut a, 100, 30));
    assert!(f.contains("run now") && f.contains("history"), "{f}");
    let mut a = t.app();
    tab_to(&mut a, 9);
    let f = text(&render(&mut a, 120, 30));
    assert!(
        f.contains("approve") && f.contains("reject") && f.contains("edit"),
        "{f}"
    );
}

#[test]
fn empty_tabs_say_what_to_do() {
    let t = t();
    let mut a = t.app();
    tab_to(&mut a, 8);
    assert!(text(&render(&mut a, 100, 30)).contains("No jobs yet"));
    tab_to(&mut a, 9);
    assert!(text(&render(&mut a, 100, 30)).contains("Nothing is waiting"));
    // keys on an empty tab do nothing and do not panic
    press(&mut a, " xDefar");
    assert_eq!(a.pending_count(), 0);
}

#[test]
fn jobs_table_has_next_run_and_cost_columns_and_a_budget_prompt_stages_a_change() {
    let t = t();
    t.job_setup();
    let mut r = RunRecord::begin("daily-learn", "manual");
    r.cost_usd = 0.0123;
    r.cost_estimated = true;
    r.finish("ok", "read");
    jobrun::append_run(&t.env, &r).unwrap();
    let mut app = t.app();
    tab_to(&mut app, 8);
    let s = text(&render(&mut app, 110, 30));
    assert!(
        s.contains("Next") && s.contains("by hand") && s.contains("off"),
        "{s}"
    );
    assert!(s.contains("$0.0123"), "cost in the row: {s}");
    assert!(s.contains("includes estimates"), "{s}");
    // the same table fits 80 columns and keeps the Next column
    let s80 = text(&render(&mut app, 80, 24));
    assert!(s80.contains("Next") && s80.contains("daily-learn"), "{s80}");
    // b opens the budget prompt; a bad amount is refused with a reason
    press(&mut app, "b");
    assert!(matches!(app.mode, Mode::JobBudget(_)));
    press(&mut app, "abc");
    app.on_key(key(KeyCode::Enter));
    assert!(text(&render(&mut app, 110, 30)).contains("not an amount above zero"));
    app.on_key(key(KeyCode::Esc));
    let job_file = t.sb.home().join(".claude/kanban-kit/jobs/daily-learn.json");
    let before = fs::read_to_string(&job_file).unwrap();
    press(&mut app, "b");
    press(&mut app, "0.01 0.02");
    app.on_key(key(KeyCode::Enter));
    assert_eq!(app.pending_count(), 1);
    assert_eq!(
        fs::read_to_string(&job_file).unwrap(),
        before,
        "staging writes nothing"
    );
    assert!(text(&render(&mut app, 110, 30)).contains("budget: per run $0.0100"));
    press(&mut app, "w");
    let prev = text(&render(&mut app, 110, 30));
    assert!(
        prev.contains("per_run_usd") && prev.contains("0.01"),
        "{prev}"
    );
    press(&mut app, "y");
    let v: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&job_file).unwrap()).unwrap();
    assert_eq!(v["budget"]["per_run_usd"], 0.01);
    assert_eq!(v["budget"]["per_day_usd"], 0.02);
}

#[test]
fn run_now_on_a_job_that_is_running_shows_a_popup_and_stages_nothing() {
    let t = t();
    t.job_setup();
    let dir = t.sb.home().join(".claude/kanban-kit/state");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("daily-learn.running"),
        json!({"pid": std::process::id(), "started": "2026-12-14T08:00:00Z"}).to_string(),
    )
    .unwrap();
    let mut app = t.app();
    tab_to(&mut app, 8);
    let s = text(&render(&mut app, 110, 30));
    assert!(s.contains("running now"), "{s}");
    press(&mut app, "r");
    assert_eq!(app.pending_count(), 0);
    let m = text(&render(&mut app, 110, 30));
    assert!(
        m.contains("is running now") && m.contains(&std::process::id().to_string()),
        "{m}"
    );
}

#[test]
fn a_setup_removal_preview_lists_what_is_kept_because_you_edited_it() {
    let t = t();
    let repo = t.sb.proj_key();
    t.install(json!({"id":"notes-sync","version":"1","description":"d","artifacts":[
        {"kind":"block","dest":"personal-project","id":"notes","text":"First line.\nSecond line.\n"},
        {"kind":"job","job":{"id":"notes-sync","enabled":false,"trigger":{"type":"manual"},
          "work":{"preset":"docs","repo":repo,"command":"kakemono convert {input} -o {output}","output_dir":".kk/c"}}}
    ]}));
    let p = t.sb.proj().join("CLAUDE.local.md");
    let edited = fs::read_to_string(&p)
        .unwrap()
        .replace("Second line.", "Second, mine.");
    fs::write(&p, edited).unwrap();
    let mut app = t.app();
    tab_to(&mut app, 7);
    for _ in 0..40 {
        app.on_key(key(KeyCode::Down));
    }
    press(&mut app, " ");
    press(&mut app, "w");
    let prev = text(&render(&mut app, 110, 40));
    assert!(
        prev.contains("kept") && prev.contains("edited by you"),
        "the preview says what stays: {prev}"
    );
    press(&mut app, "y");
    assert!(fs::read_to_string(&p).unwrap().contains("Second, mine."));
    assert!(
        fs::read_to_string(t.sb.proj().join(".git/info/exclude"))
            .unwrap()
            .contains("/CLAUDE.local.md"),
        "the file with your text stays hidden from git"
    );
}

#[test]
fn y_after_a_slow_preview_still_writes_the_previewed_text() {
    let t = t();
    t.job_setup();
    t.item("Never rename files.", "personal-project");
    let mut app = t.app();
    tab_to(&mut app, 9);
    press(&mut app, " ");
    press(&mut app, "w");
    // a second later the clock has moved: the record's time must not make the text differ
    std::thread::sleep(std::time::Duration::from_millis(1100));
    press(&mut app, "y");
    let s = text(&render(&mut app, 110, 30));
    assert!(
        !s.contains("changed since the last preview"),
        "the preview is the write: {s}"
    );
    assert!(fs::read_to_string(t.sb.proj().join("CLAUDE.local.md"))
        .unwrap()
        .contains("Never rename files."));
}

#[test]
fn a_long_history_scrolls_and_escape_closes_it() {
    let t = t();
    t.job_setup();
    for i in 0..40 {
        let mut r = RunRecord::begin("daily-learn", "tick");
        r.finish("ok", format!("run number {i}"));
        jobrun::append_run(&t.env, &r).unwrap();
    }
    let mut app = t.app();
    tab_to(&mut app, 8);
    app.on_key(key(KeyCode::Enter));
    let top = text(&render(&mut app, 80, 24));
    assert!(
        top.contains("run number 39") && !top.contains("run number 0\n"),
        "{top}"
    );
    for _ in 0..3 {
        app.on_key(key(KeyCode::PageDown));
    }
    let down = text(&render(&mut app, 80, 24));
    assert_ne!(top, down, "the view moved");
    assert!(top.contains("today $"), "today's total in the title: {top}");
    app.on_key(key(KeyCode::Esc));
    assert!(matches!(app.mode, Mode::List));
}

#[test]
fn i_installs_a_new_setup_from_a_file_after_the_preview_and_y() {
    let t = t();
    let file = t.sb.dir.path().join("note.json");
    fs::write(
        &file,
        json!({"id":"note-setup","version":"1","description":"d","artifacts":[
            {"kind":"file","path":".kk/hello.txt","text":"hello\n"}]})
        .to_string(),
    )
    .unwrap();
    let mut app = t.app();
    tab_to(&mut app, 7);
    press(&mut app, "I");
    assert!(matches!(app.mode, Mode::SetupFile(_)));
    press(&mut app, file.to_str().unwrap());
    app.on_key(key(KeyCode::Enter));
    let m = text(&render(&mut app, 110, 30));
    assert!(m.contains("install of setup note-setup"), "{m}");
    assert!(
        !t.sb.proj().join(".kk/hello.txt").exists(),
        "staging writes nothing"
    );
    app.on_key(key(KeyCode::Char('x')));
    assert_eq!(app.pending_count(), 1);
    press(&mut app, "w");
    let pv = text(&render(&mut app, 110, 30));
    assert!(pv.contains("hello.txt"), "{pv}");
    assert!(!t.sb.proj().join(".kk/hello.txt").exists());
    press(&mut app, "y");
    assert!(t.sb.proj().join(".kk/hello.txt").exists());
    assert_eq!(kit_core::setup::read_records(&t.env).unwrap().len(), 1);
}

#[test]
fn forty_items_long_ids_and_tiny_terminals_do_not_overflow_or_panic() {
    let t = t();
    t.job_setup();
    for i in 0..40 {
        t.item(
            &format!("Rule number {i} with Tiếng Việt có dấu 😀 日本語"),
            "personal-project",
        );
    }
    let mut app = t.app();
    for tab in [8usize, 9, 7] {
        while app.tab != tab {
            app.on_key(key(KeyCode::Tab));
        }
        for (w, h) in [(80u16, 24u16), (110, 30), (20, 5), (1, 1)] {
            for _ in 0..3 {
                app.on_key(key(KeyCode::PageDown));
            }
            let b = render(&mut app, w, h);
            let s = text(&b);
            assert!(s.lines().count() <= h as usize, "{w}x{h}");
            assert!(
                s.lines().all(|l| l.chars().count() <= w as usize * 2),
                "{w}x{h}"
            );
        }
    }
    // the cursor stays in view in the long inbox
    while app.tab != 9 {
        app.on_key(key(KeyCode::Tab));
    }
    for _ in 0..39 {
        app.on_key(key(KeyCode::Down));
    }
    let s = text(&render(&mut app, 80, 24));
    assert!(s.contains("Rule number") && s.contains("row 40/40"), "{s}");
}

#[test]
fn a_proposal_the_cli_applied_meanwhile_is_not_written_a_second_time() {
    let t = t();
    t.job_setup();
    let id = t.item("Never rename files.", "personal-project");
    let mut app = t.app();
    tab_to(&mut app, 9);
    let _ = text(&render(&mut app, 110, 30)); // the TUI has read the item as pending
                                              // the CLI applies it while the TUI shows it
    let item = inbox::get(&t.env, id).unwrap();
    Engine::new(t.env.clone())
        .apply_ops(&[Op::LessonApply(kit_core::lesson::LessonApply {
            item,
            at: None,
        })])
        .unwrap();
    press(&mut app, " ");
    press(&mut app, "w");
    press(&mut app, "y");
    let body = fs::read_to_string(t.sb.proj().join("CLAUDE.local.md")).unwrap();
    assert_eq!(body.matches("kanban-kit:begin").count(), 1, "{body}");
}

/// Every row of the screen that starts with a box border ends with one, read from the cells
/// themselves: a wide character, a long id or a long quote never pushes the right border out
/// or leaves half a cell.
fn borders_intact(b: &Buffer, what: &str) {
    let w = b.area.width;
    for y in 0..b.area.height {
        let left = b[(0, y)].symbol().to_string();
        if matches!(left.as_str(), "│" | "├" | "╭" | "╰") {
            let right = b[(w - 1, y)].symbol().to_string();
            assert!(
                matches!(right.as_str(), "│" | "┤" | "╮" | "╯"),
                "{what}: row {y} starts with a border {left:?} and ends with {right:?}"
            );
        }
    }
}

#[test]
fn history_preview_message_and_help_fit_with_none_one_and_forty_rows() {
    for rows in [0usize, 1, 40] {
        let t = t();
        if rows > 0 {
            t.job_setup();
            for i in 0..3 {
                let mut r = RunRecord::begin("daily-learn", "manual");
                r.cost_usd = 0.001 * (i + 1) as f64;
                r.finish(
                    "ok",
                    format!("{} 日本語 😀 Tiếng Việt", "read sessions ".repeat(20)),
                );
                jobrun::append_run(&t.env, &r).unwrap();
            }
        }
        for i in 0..rows {
            t.item(
                &format!(
                    "{}-{i} Tiếng Việt có dấu 😀 日本語 {}",
                    "a-very-long-rule-id".repeat(4),
                    "quote ".repeat(70)
                ),
                "personal-project",
            );
        }
        for (w, h) in [(80u16, 24u16), (110, 30), (20, 5), (1, 1)] {
            let mut app = t.app();
            let check = |app: &mut App, what: &str| {
                let b = render(app, w, h);
                if w >= 80 {
                    borders_intact(&b, &format!("{rows} rows {w}x{h} {what}"));
                }
            };
            // the help
            press(&mut app, "?");
            check(&mut app, "help");
            app.on_key(key(KeyCode::Esc));
            // a message
            tab_to(&mut app, 9);
            press(&mut app, "y");
            check(&mut app, "message");
            app.on_key(key(KeyCode::Esc));
            // the preview of an approval
            if rows > 0 {
                press(&mut app, " w");
                check(&mut app, "preview");
                app.on_key(key(KeyCode::Esc));
            }
            // the history of a job
            if rows > 0 {
                tab_to(&mut app, 8);
                app.on_key(key(KeyCode::Enter));
                check(&mut app, "history");
                for _ in 0..5 {
                    app.on_key(key(KeyCode::PageDown));
                }
                check(&mut app, "history scrolled");
                app.on_key(key(KeyCode::Esc));
            }
        }
    }
}

#[test]
fn a_skipped_run_keeps_its_cost_at_80_columns_and_an_unreadable_job_file_is_named() {
    let t = t();
    t.job_setup();
    let mut r = RunRecord::begin("daily-learn", "tick");
    r.finish("skipped", "nothing new");
    jobrun::append_run(&t.env, &r).unwrap();
    // a job file that cannot be read does not vanish without a word
    let bad = t.sb.home().join(".claude/kanban-kit/jobs/broken.json");
    fs::write(&bad, "{\"id\": \"bro").unwrap();
    let mut app = t.app();
    tab_to(&mut app, 8);
    let s = text(&render(&mut app, 80, 24));
    assert!(s.contains("skipped") && s.contains("$0.0000"), "{s}");
    assert!(!s.contains("$-0"), "no negative zero: {s}");
    let s = text(&render(&mut app, 110, 30));
    assert!(s.contains("cannot be read"), "{s}");
}

#[test]
fn a_removal_proposal_has_a_headline_in_the_list() {
    let t = t();
    t.job_setup();
    inbox::add(
        &t.env,
        vec![NewItem {
            kind: "remove".into(),
            category: "personal-project".into(),
            text: String::new(),
            why: "no longer true".into(),
            block: Some("item-3".into()),
            area: None,
            evidence: vec![],
            job: "daily-learn".into(),
        }],
    )
    .unwrap();
    let mut app = t.app();
    tab_to(&mut app, 9);
    let s = text(&render(&mut app, 110, 30));
    assert!(s.contains("remove block item-3"), "{s}");
}

#[test]
fn long_lines_wrap_instead_of_being_cut_at_the_box_edge() {
    let t = t();
    t.job_setup();
    let long = format!("{} ZETA-TAIL", "word ".repeat(80));
    t.item(&long, "personal-project");
    let mut r = RunRecord::begin("daily-learn", "manual");
    r.finish("failed", format!("{} OMEGA-TAIL", "reason ".repeat(60)));
    jobrun::append_run(&t.env, &r).unwrap();
    for (w, h) in [(80u16, 24u16), (110, 30)] {
        let mut app = t.app();
        // the history of the job: the end of the long message is on the screen
        tab_to(&mut app, 8);
        app.on_key(key(KeyCode::Enter));
        let s = text(&render(&mut app, w, h));
        assert!(s.contains("OMEGA-TAIL"), "history {w}x{h}: {s}");
        app.on_key(key(KeyCode::Esc));
        // the diff of an approval: the end of the long line is on the screen
        tab_to(&mut app, 9);
        press(&mut app, " w");
        let mut b = render(&mut app, w, h);
        let mut seen = String::new();
        for _ in 0..12 {
            seen.push_str(&text(&b));
            if seen.replace(['│', ' ', '\n'], "").contains("ZETA-TAIL") {
                break;
            }
            app.on_key(key(KeyCode::PageDown));
            b = render(&mut app, w, h);
        }
        assert!(
            seen.replace(['│', ' ', '\n'], "").contains("ZETA-TAIL"),
            "preview {w}x{h}: the end of the long line never appears: {seen}"
        );
        borders_intact(&b, "preview");
        app.on_key(key(KeyCode::Esc));
        // a long message in a popup
        app.mode = Mode::Message(format!("{} END-OF-POPUP", "long sentence ".repeat(40)));
        let s = text(&render(&mut app, w, h));
        assert!(
            s.replace(['│', ' ', '\n'], "").contains("END-OF-POPUP"),
            "popup {w}x{h}: {s}"
        );
    }
}

#[test]
fn i_takes_the_name_of_a_built_in_setup_where_a_path_goes() {
    let t = t();
    let mut app = t.app();
    tab_to(&mut app, 7);
    press(&mut app, "I");
    press(&mut app, "daily-learn");
    app.on_key(key(KeyCode::Enter));
    app.on_key(key(KeyCode::Char('x'))); // closes the "staged" notice
    press(&mut app, "w");
    let s = text(&render(&mut app, 110, 30));
    assert!(
        s.contains("daily-learn") && s.contains("Diff preview"),
        "{s}"
    );
}
