//! The Turn off dialog (KAK-34): board strings, visuals, element conformance, every control, the
//! preview and the write of `kanban-kit disable` in a sandbox HOME. Everything is headless; the
//! only program started besides the headless binary is `kanban-kit` itself (or a stub of it), in
//! a HOME and a project of a temp folder. The real `~/.claude*` is never read or written.

mod common;

use common::*;
use kit_app::design_test;
use kit_app::sample;
use kit_app::screens::{loaded, turnoff};
use kit_app::state::Route;
use kit_app::widgets::record::Element;
use std::collections::BTreeMap;

// ------------------------------------------------------------------------------------- strings

#[test]
fn turnoff_has_every_board_string() {
    let list = drawn(&sample_cfg(), Route::Turnoff);
    let missing = missing_strings("Turnoff", &list);
    assert!(missing.is_empty(), "board strings not drawn: {missing:?}");
}

#[test]
fn turnoff_dump_text_of_the_binary_has_every_board_string() {
    let o = app(&["--sample", "--screen", "Turnoff", "--dump-text"]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_lowercase();
    let lines: Vec<&str> = out.lines().collect();
    for s in board_strings("Turnoff") {
        assert!(lines.contains(&s.to_lowercase().as_str()), "missing {s:?}");
    }
    assert!(out.contains("enabledmcpservers") && out.contains("computer-use"));
    assert!(out.contains("~/.claude/backups/kanban-kit/"));
}

// ------------------------------------------------------------------------- visuals and elements

#[test]
fn turnoff_draws_every_board_visual() {
    design_test::assert_draws_every_visual("Turnoff");
    let list = drawn(&sample_cfg(), Route::Turnoff);
    assert!(list
        .iter()
        .any(|e| e.kind == "icon" && e.name.as_deref() == Some("bulb") && e.w == 44.0));
    // the modal: 640 x 650, a 2.5 px border, radius 16, shadow 6, in the middle of the frame
    let d = list.iter().find(|e| e.kind == "dialog").expect("a dialog");
    assert_eq!((d.x, d.y, d.w, d.h), (400.0, 80.0, 640.0, 650.0));
    assert_eq!((d.border, d.radius, d.shadow), (2.5, 16.0, 6.0));
    // a removed line is on coral, an added one on mint, the other lines on nothing
    let fills: Vec<_> = list
        .iter()
        .filter(|e| e.name.as_deref() == Some("diff-line"))
        .map(|e| e.fill.unwrap())
        .collect();
    assert_eq!(
        fills,
        vec![[255, 228, 220]; 3]
            .into_iter()
            .chain([[220, 249, 239]])
            .collect::<Vec<_>>()
    );
}

#[test]
fn turnoff_matches_board_elements() {
    matches_board("Turnoff", Route::Turnoff);
}

// ------------------------------------------------------------------------------------- controls

fn open_dialog(h: &mut H, n: usize) {
    let buttons = turn_off_buttons(&frame(h));
    click(h, center(&buttons[n]));
    assert_eq!(route(h), Route::Turnoff);
}

#[test]
fn turnoff_cancel_closes_the_dialog_and_goes_back_to_the_list() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    open_dialog(&mut h, 0);
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Hủy")));
    assert_eq!(route(&h), Route::Loaded);
    assert!(!texts(&frame(&mut h)).contains(&"Tắt computer-use?".to_string()));
    assert!(turnoff::target(&h.ctx).is_none());
}

#[test]
fn turnoff_escape_and_a_click_on_the_scrim_also_close_it() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    open_dialog(&mut h, 1);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(route(&h), Route::Loaded);
    open_dialog(&mut h, 1);
    click(&mut h, egui::pos2(100.0, 700.0));
    assert_eq!(route(&h), Route::Loaded);
}

#[test]
fn turnoff_a_button_under_the_scrim_does_nothing() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    open_dialog(&mut h, 0);
    // the Turn off buttons of the list are drawn under the scrim; the one of row 5 is outside the modal
    let list = frame(&mut h);
    let under = turn_off_buttons(&list)[4].clone();
    click(&mut h, center(&under));
    // a click on the scrim closes the dialog, it does not open another one
    assert_eq!(route(&h), Route::Loaded);
    assert!(!texts(&frame(&mut h)).iter().any(|t| t == "Tắt tmp-notes?"));
}

#[test]
fn turnoff_the_pills_show_the_tokens_of_the_row_and_the_start_context_before_and_after() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    open_dialog(&mut h, 1); // legacy-deploy-v1: 1.2k tokens, user scope
    let t = texts(&frame(&mut h));
    assert!(t.contains(&"−1.2k tokens".to_string()), "{t:?}");
    assert!(
        t.contains(&"27.9k → 26.7k, vẫn trên giới hạn 25k".to_string()),
        "{t:?}"
    );
    assert!(
        t.contains(&"User".to_string()),
        "a user-scope row says User"
    );
    assert!(t.iter().any(|s| s.ends_with("--scope user --dry-run")));
    // the row of the board: 3.4k takes it under the limit
    let mut h = harness(&sample_cfg(), Route::Loaded);
    open_dialog(&mut h, 0);
    let t = texts(&frame(&mut h));
    assert!(t.contains(&"−3.4k tokens".to_string()));
    assert!(t.contains(&"27.9k → 24.5k, dưới giới hạn 25k".to_string()));
    assert!(t.contains(&"Project".to_string()));
}

#[test]
fn turnoff_a_running_session_adds_one_line_and_does_not_block() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    h.state_mut()
        .state
        .data
        .sample
        .as_mut()
        .unwrap()
        .loaded
        .running = true;
    open_dialog(&mut h, 0);
    let list = frame(&mut h);
    assert!(texts(&list).contains(&"một phiên đang chạy trong dự án này".to_string()));
    assert_eq!(
        button(&list, "Tắt mục này").fill,
        Some([255, 122, 89]),
        "still enabled"
    );
}

#[test]
fn turnoff_without_a_start_context_says_so_and_never_invents_numbers() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    h.state_mut()
        .state
        .data
        .sample
        .as_mut()
        .unwrap()
        .loaded
        .start_tokens = None;
    open_dialog(&mut h, 0);
    let t = texts(&frame(&mut h));
    assert!(
        t.contains(&"chưa đo start context của phiên nào".to_string()),
        "{t:?}"
    );
}

#[test]
fn turnoff_opened_without_a_click_is_for_the_first_unused_row() {
    let t = texts(&drawn(&sample_cfg(), Route::Turnoff));
    assert!(t.contains(&"Tắt computer-use?".to_string()));
}

#[test]
fn turnoff_the_command_text_names_the_kind_the_name_and_the_scope() {
    let r = |k: &str, n: &str| sample::loaded::Row {
        kind: k.into(),
        name: n.into(),
        scope: "user".into(),
        ..Default::default()
    };
    assert_eq!(
        turnoff::command_text(&r("mcp", "computer-use"), "project"),
        "kanban-kit disable mcp computer-use --dry-run"
    );
    assert_eq!(
        turnoff::command_text(&r("skill", "x"), "user"),
        "kanban-kit disable skill x --scope user --dry-run"
    );
    assert_eq!(turnoff::scope_flag("local"), Some("project"));
    assert_eq!(turnoff::scope_flag("managed"), None);
}

#[test]
fn turnoff_parses_the_json_of_the_command() {
    let p = turnoff::parse(
        r#"{"changed":true,"dry_run":false,"files":[{"path":"/a","diff":"--- a\n+++ b\n"}],"backup":"/b","backups":["/b"],"notes":["n1","n2"]}"#,
    )
    .unwrap();
    assert!(p.changed);
    assert_eq!(p.files[0].path, "/a");
    assert_eq!(p.backups, vec!["/b".to_string()]);
    assert_eq!(p.notes, vec!["n1".to_string(), "n2".to_string()]);
    assert!(turnoff::parse("not json")
        .unwrap_err()
        .contains("Chưa ghi gì"));
}

// ------------------------------------------------------------------- the real command, sandboxed

/// The row of `name` in the latest frame: its Turn off button.
fn button_of(list: &[Element], name: &str) -> Element {
    let y = list
        .iter()
        .find(|e| e.kind == "text" && e.text.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no row {name}: {:?}", texts(list)))
        .y;
    turn_off_buttons(list)
        .into_iter()
        .min_by(|a, b| (a.y - y).abs().partial_cmp(&(b.y - y).abs()).unwrap())
        .expect("a Turn off button")
}

fn kit_dry_run(sb: &Sandbox, kind: &str, name: &str) -> serde_json::Value {
    let out = std::process::Command::new(real_kit())
        .args([
            "disable",
            kind,
            name,
            "--json",
            "--scope",
            "project",
            "--dry-run",
        ])
        .current_dir(&sb.project)
        .output()
        .expect("kanban-kit runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn turnoff_shows_what_the_command_prints_verbatim() {
    let sb = Sandbox::new();
    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "computer-use")));
    let list = frame(&mut h);
    let t = texts(&list);
    let cli = kit_dry_run(&sb, "mcp", "computer-use");
    assert_eq!(cli["changed"], true);
    assert!(t.contains(&"Tắt computer-use?".to_string()), "{t:?}");
    // files[].diff, line by line, as the command prints it (a line is recorded whole, even when it is
    // cut to fit the dialog), and the path of the file
    let diff = cli["files"][0]["diff"].as_str().unwrap();
    for line in diff.lines() {
        assert!(
            t.contains(&line.trim().to_string()),
            "diff line {line:?} missing: {t:?}"
        );
    }
    assert!(!cli["files"][0]["path"].as_str().unwrap().is_empty());
    // the scope is the row's, the folder is the project
    assert!(t.contains(&"Project".to_string()));
    assert!(t.contains(&sb.project.display().to_string()));
    // the backup folder of this HOME, with ~ for the home folder
    assert!(
        t.iter()
            .any(|s| s.replace('\\', "/") == "~/.claude/backups/kanban-kit/"),
        "{t:?}"
    );
    // nothing was written by looking
    let after = std::fs::read(sb.claude_json()).unwrap();
    assert!(String::from_utf8_lossy(&after).contains("computer-use"));
    assert!(!sb.home.join(".claude/backups").exists());
}

#[test]
fn turnoff_cancel_changes_nothing_on_disk() {
    let sb = Sandbox::new();
    let before = std::fs::read(sb.claude_json()).unwrap();
    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "computer-use")));
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Hủy")));
    assert_eq!(route(&h), Route::Loaded);
    assert_eq!(
        std::fs::read(sb.claude_json()).unwrap(),
        before,
        "file bytes identical"
    );
    assert!(
        !sb.home.join(".claude/backups").exists(),
        "no backup was made"
    );
    assert!(turnoff::offs(&h.ctx).is_empty());
}

fn lines_of(s: &str) -> BTreeMap<String, i32> {
    let mut m = BTreeMap::new();
    for l in s.lines() {
        *m.entry(l.to_string()).or_insert(0) += 1;
    }
    m
}

/// The lines only one of the two texts has: (removed from `before`, added in `after`).
fn changed_lines(before: &str, after: &str) -> (BTreeMap<String, i32>, BTreeMap<String, i32>) {
    let (b, a) = (lines_of(before), lines_of(after));
    let sub = |x: &BTreeMap<String, i32>, y: &BTreeMap<String, i32>| {
        x.iter()
            .filter_map(|(k, n)| {
                let d = n - y.get(k).copied().unwrap_or(0);
                (d > 0).then(|| (k.clone(), d))
            })
            .collect::<BTreeMap<_, _>>()
    };
    (sub(&b, &a), sub(&a, &b))
}

#[test]
fn turnoff_a_real_write_changes_only_the_lines_the_dialog_showed_and_keeps_a_backup() {
    let sb = Sandbox::new();
    let real_before = sb.real_traces();
    let before = std::fs::read_to_string(sb.claude_json()).unwrap();
    // a second key in the file, so "every other byte" has something to keep
    let before = before.replacen("{\"projects\"", "{\"theme\":\"dark\",\"projects\"", 1);
    std::fs::write(sb.claude_json(), &before).unwrap();

    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "computer-use")));
    // what the dialog shows: the diff lines the command printed
    let shown = texts(&frame(&mut h));
    let cli = kit_dry_run(&sb, "mcp", "computer-use");
    let diff = cli["files"][0]["diff"].as_str().unwrap().to_string();
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Tắt mục này")));

    // the dialog is gone and the row says it waits for a rescan; when a Claude Code is running
    // the command warns that it may undo the change, and the dialog stays until it is read
    if route(&h) == Route::Turnoff {
        let t = texts(&frame(&mut h));
        assert!(
            t.iter()
                .any(|s| s.starts_with("Đã ghi.") && s.contains("claude")),
            "{t:?}"
        );
        let list = frame(&mut h);
        click(&mut h, center(&button(&list, "Đóng")));
    }
    assert_eq!(route(&h), Route::Loaded);
    let t = texts(&frame(&mut h));
    assert!(t.contains(&"Đã tắt, chờ quét lại".to_string()), "{t:?}");
    // the file: only the lines of the diff changed
    let after = std::fs::read_to_string(sb.claude_json()).unwrap();
    assert_ne!(before, after);
    assert!(!after.contains("\"enabledMcpServers\":[\"computer-use\"]"));
    assert!(after.contains("\"theme\":\"dark\""), "the other keys stay");
    let (removed, added) = changed_lines(&before, &after);
    let mut want_removed = BTreeMap::new();
    let mut want_added = BTreeMap::new();
    for l in diff.lines() {
        if l.starts_with("---") || l.starts_with("+++") || l.starts_with("@@") {
            continue;
        }
        if let Some(r) = l.strip_prefix('-') {
            *want_removed.entry(r.to_string()).or_insert(0) += 1;
        } else if let Some(a) = l.strip_prefix('+') {
            *want_added.entry(a.to_string()).or_insert(0) += 1;
        }
    }
    assert_eq!(removed, want_removed, "the removed lines are the dialog's");
    assert_eq!(added, want_added, "the added lines are the dialog's");
    assert!(
        shown.iter().any(|s| s.starts_with('-') && s.len() > 20),
        "the dialog showed them: {shown:?}"
    );
    // the backup: the file as it was, kept under the sandbox HOME
    let offs = turnoff::offs(&h.ctx);
    assert_eq!(offs.len(), 1);
    let backup = std::path::PathBuf::from(&offs[0].backups[0]);
    assert!(backup.starts_with(&sb.home), "{backup:?}");
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), before);
    // the real ~/.claude.json was not touched
    assert_eq!(sb.real_traces(), real_before);
}

#[test]
fn turnoff_a_second_row_can_be_turned_off_as_a_skill_with_its_own_file() {
    let sb = Sandbox::new();
    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "old-changelog")));
    let t = texts(&frame(&mut h));
    assert!(t.contains(&"Tắt old-changelog?".to_string()));
    assert!(
        t.contains(&"User".to_string()),
        "a skill of the user is a user scope"
    );
    assert!(t.iter().any(|s| s.contains("skillOverrides")), "{t:?}");
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Tắt mục này")));
    let settings = std::fs::read_to_string(sb.home.join(".claude/settings.json")).unwrap();
    assert!(
        settings.contains("\"old-changelog\": \"off\""),
        "{settings}"
    );
}

#[cfg(unix)]
#[test]
fn turnoff_confirm_is_disabled_when_nothing_would_change() {
    let sb = Sandbox::new();
    sb.stub(r#"printf '%s\n' '{"changed":false,"dry_run":true,"files":[],"backups":[],"notes":["already off"]}'"#);
    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "computer-use")));
    let list = frame(&mut h);
    let t = texts(&list);
    assert!(t.contains(&"already off".to_string()), "{t:?}");
    let confirm = button(&list, "Tắt mục này");
    assert_eq!(confirm.fill, Some([243, 236, 224]), "muted: disabled");
    click(&mut h, center(&confirm));
    assert_eq!(
        route(&h),
        Route::Turnoff,
        "a click on a disabled button does nothing"
    );
    assert_eq!(
        sb.calls().len(),
        1,
        "only the dry run ran: {:?}",
        sb.calls()
    );
    assert!(sb.calls()[0].contains("--dry-run"));
}

#[cfg(unix)]
#[test]
fn turnoff_an_error_of_the_command_is_shown_and_nothing_is_written() {
    let sb = Sandbox::new();
    sb.stub("echo \"error: /x/.claude.json: invalid JSON: key must be a string\" >&2; exit 2");
    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "computer-use")));
    let list = frame(&mut h);
    let t = texts(&list);
    let e = t
        .iter()
        .find(|s| s.contains(".claude.json"))
        .expect("the file is named");
    assert!(
        e.contains("invalid JSON") && e.contains("Chưa ghi gì") && !e.starts_with("error:"),
        "{e}"
    );
    assert_eq!(button(&list, "Tắt mục này").fill, Some([243, 236, 224]));
    assert_eq!(sb.calls().len(), 1);
}

#[cfg(unix)]
#[test]
fn turnoff_a_failed_write_keeps_the_dialog_open_with_the_reason() {
    let sb = Sandbox::new();
    sb.stub(
        r#"case "$*" in *--dry-run*) printf '%s\n' '{"changed":true,"dry_run":true,"files":[{"path":"/x/.claude.json","diff":"--- a\n+++ b\n@@ -1 +1 @@\n-a\n+b\n"}],"backups":[],"notes":[]}';; *) echo "error: /x/.claude.json: Permission denied (os error 13)" >&2; exit 1;; esac"#,
    );
    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "computer-use")));
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Tắt mục này")));
    assert_eq!(route(&h), Route::Turnoff, "the dialog stays");
    let t = texts(&frame(&mut h));
    assert!(
        t.iter()
            .any(|s| s.contains("Permission denied") && s.contains("Chưa ghi gì")),
        "{t:?}"
    );
    assert!(turnoff::offs(&h.ctx).is_empty());
    // a second click does not try again
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Tắt mục này")));
    assert_eq!(
        sb.calls().len(),
        2,
        "one dry run and one write: {:?}",
        sb.calls()
    );
}

#[cfg(unix)]
#[test]
fn turnoff_confirm_clicked_twice_writes_once() {
    let sb = Sandbox::new();
    sb.stub(
        r#"case "$*" in *--dry-run*) printf '%s\n' '{"changed":true,"dry_run":true,"files":[{"path":"/x/f","diff":"--- a\n+++ b\n@@ -1 +1 @@\n-a\n+b\n"}],"backups":[],"notes":[]}';; *) printf '%s\n' '{"changed":true,"dry_run":false,"files":[],"backups":["/x/backup"],"notes":[]}';; esac"#,
    );
    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "computer-use")));
    let list = frame(&mut h);
    let at = center(&button(&list, "Tắt mục này"));
    // two clicks, one right after the other, without a frame in between
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(2);
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            });
        }
    }
    h.run_steps(4);
    let writes = sb
        .calls()
        .iter()
        .filter(|c| !c.contains("--dry-run"))
        .count();
    assert_eq!(writes, 1, "{:?}", sb.calls());
    assert_eq!(turnoff::offs(&h.ctx).len(), 1);
}

#[test]
fn turnoff_an_item_the_command_cannot_change_from_here_has_no_dialog_to_confirm() {
    // a scope the command does not take: the row has Turn off disabled (see the loaded tests); an
    // unknown scope never reaches the command
    assert_eq!(
        loaded::block_reason(&sample::loaded::Row {
            scope: "managed".into(),
            controllable: "yes".into(),
            ..Default::default()
        })
        .map(|s| s.contains("managed")),
        Some(true)
    );
}

#[test]
fn turnoff_the_empty_folder_shows_the_state_card_and_no_dialog() {
    let sb = Sandbox::new();
    let empty = tempfile::tempdir().unwrap();
    let cfg = kit_app::cli::Config {
        projects: Some(empty.path().to_path_buf()),
        ..sb.config()
    };
    let list = drawn(&cfg, Route::Turnoff);
    let t = texts(&list);
    assert!(t.contains(&"Dự án trống".to_string()), "{t:?}");
    assert!(!list.iter().any(|e| e.kind == "dialog"));
    assert!(!t.iter().any(|s| s == "0" || s.contains("$-0.00")));
}

#[test]
fn turnoff_real_data_names_the_row_and_the_command_of_the_fixture() {
    let sb = Sandbox::new();
    let list = drawn(&sb.config(), Route::Turnoff);
    let t = texts(&list);
    // the first unused row of the project is the one the dialog is for; its numbers are the list's
    let first = t
        .iter()
        .find(|s| s.starts_with("Tắt ") && s.ends_with('?'))
        .expect("a dialog title");
    let name = first.trim_start_matches("Tắt ").trim_end_matches('?');
    assert!(t.contains(&name.to_string()), "{first}: {t:?}");
    assert!(t
        .iter()
        .any(|s| s.starts_with("kanban-kit disable ") && s.ends_with("--dry-run")));
    assert!(t.iter().any(|s| s.starts_with("--- a/")), "{t:?}");
    assert!(!t
        .iter()
        .any(|s| s.contains("panicked") || s.contains("os error")));
}

#[test]
fn turnoff_no_test_starts_the_app_without_a_headless_flag() {
    // the helper of this suite refuses an argument list with neither flag
    let r = std::panic::catch_unwind(|| app(&["--sample"]));
    assert!(r.is_err());
    let _ = loaded::TAB_ALL;
}

#[cfg(unix)]
#[test]
fn turnoff_warnings_on_stderr_are_shown_before_the_notes() {
    let sb = Sandbox::new();
    sb.stub(r#"echo "warning: a claude process is running; it rewrites ~/.claude.json itself" >&2; printf '%s\n' '{"changed":true,"dry_run":true,"files":[{"path":"/x/f","diff":"--- a\n+++ b\n@@ -1 +1 @@\n-a\n+b\n"}],"backups":[],"notes":["a note"]}'"#);
    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "computer-use")));
    let t = texts(&frame(&mut h));
    assert!(
        t.iter()
            .any(|s| s.starts_with("warning: a claude process is running") && s.contains("a note")),
        "{t:?}"
    );
}

#[cfg(unix)]
#[test]
fn turnoff_a_long_diff_line_wraps_so_the_whole_edit_is_on_screen() {
    let sb = Sandbox::new();
    let long = "x".repeat(300);
    sb.stub(&format!(r#"printf '%s\n' '{{"changed":true,"dry_run":true,"files":[{{"path":"/x/f","diff":"--- a\n+++ b\n@@ -1 +1 @@\n-{long}\n+{long}y\n"}}],"backups":[],"notes":[]}}'"#));
    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "computer-use")));
    let list = frame(&mut h);
    // 3 header lines and two lines of 300 characters, wrapped in 81 characters: all of it fits
    let t = texts(&list);
    assert!(t.iter().any(|s| s.len() > 300), "{t:?}");
    assert!(
        !t.iter().any(|s| s.contains("chưa hiện hết")),
        "nothing is hidden"
    );
    let bars = list
        .iter()
        .filter(|e| e.name.as_deref() == Some("diff-line"))
        .count();
    assert_eq!(bars, 2);
}

#[cfg(unix)]
#[test]
fn turnoff_a_plan_longer_than_the_area_says_how_much_is_not_shown() {
    let sb = Sandbox::new();
    let diff: String = (0..30).map(|i| format!("+l{i}\\n")).collect();
    sb.stub(&format!(r#"printf '%s\n' '{{"changed":true,"dry_run":true,"files":[{{"path":"/x/f","diff":"{diff}"}}],"backups":[],"notes":[]}}'"#));
    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "computer-use")));
    let t = texts(&frame(&mut h));
    assert!(t.iter().any(|s| s.contains("chưa hiện hết")), "{t:?}");
}

#[test]
fn turnoff_a_very_long_name_stays_inside_the_modal() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    h.state_mut()
        .state
        .data
        .sample
        .as_mut()
        .unwrap()
        .loaded
        .rows[0]
        .name = "n".repeat(200);
    open_dialog(&mut h, 0);
    let list = frame(&mut h);
    let modal = list.iter().find(|e| e.kind == "dialog").unwrap().clone();
    for e in list.iter().filter(|e| {
        e.kind == "text"
            && e.text
                .as_deref()
                .is_some_and(|t| t.contains(&"n".repeat(200)))
    }) {
        assert!(
            e.x + e.w <= modal.x + modal.w,
            "{e:?} runs out of the modal"
        );
    }
    assert!(
        texts(&list).contains(&format!("Tắt {}?", "n".repeat(200))),
        "the whole name is recorded"
    );
}

#[test]
fn turnoff_opened_without_a_click_skips_a_first_row_that_cannot_be_turned_off() {
    let mut cfg = sample_cfg();
    cfg.sample = true;
    let mut h = harness(&cfg, Route::Turnoff);
    h.state_mut()
        .state
        .data
        .sample
        .as_mut()
        .unwrap()
        .loaded
        .rows[0]
        .ambiguous = true;
    h.run_steps(3);
    let t = texts(&frame(&mut h));
    assert!(t.contains(&"Tắt legacy-deploy-v1?".to_string()), "{t:?}");
}

#[cfg(unix)]
#[test]
fn turnoff_a_warning_the_write_prints_keeps_the_dialog_open() {
    let sb = Sandbox::new();
    sb.stub(
        r#"case "$*" in *--dry-run*) printf '%s\n' '{"changed":true,"dry_run":true,"files":[{"path":"/x/f","diff":"--- a\n+++ b\n@@ -1 +1 @@\n-a\n+b\n"}],"backups":[],"notes":[]}';; *) echo "warning: a claude process is running; it may undo this change" >&2; printf '%s\n' '{"changed":true,"dry_run":false,"files":[{"path":"/x/f","diff":"--- a\n+++ b\n@@ -1 +1 @@\n-a\n+b\n"}],"backups":["/x/backup"],"notes":[]}';; esac"#,
    );
    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "computer-use")));
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Tắt mục này")));
    assert_eq!(
        route(&h),
        Route::Turnoff,
        "the dialog stays so the warning is read"
    );
    let t = texts(&frame(&mut h));
    assert!(
        t.iter()
            .any(|s| s.starts_with("Đã ghi.") && s.contains("may undo this change")),
        "{t:?}"
    );
    assert_eq!(
        turnoff::offs(&h.ctx).len(),
        1,
        "it was written and is listed as off"
    );
}

#[cfg(unix)]
#[test]
fn turnoff_a_write_that_only_moved_the_hunk_is_not_called_different() {
    let sb = Sandbox::new();
    sb.stub(
        r#"case "$*" in *--dry-run*) printf '%s\n' '{"changed":true,"dry_run":true,"files":[{"path":"/x/f","diff":"--- a\n+++ b\n@@ -10,3 +10,3 @@\n ctx\n-a\n+b\n"}],"backups":[],"notes":[]}';; *) printf '%s\n' '{"changed":true,"dry_run":false,"files":[{"path":"/x/f","diff":"--- a\n+++ b\n@@ -11,3 +11,3 @@\n other\n-a\n+b\n"}],"backups":["/x/backup"],"notes":[]}';; esac"#,
    );
    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "computer-use")));
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Tắt mục này")));
    assert_eq!(
        route(&h),
        Route::Loaded,
        "same removed and added lines: done"
    );
}

#[cfg(unix)]
#[test]
fn turnoff_a_write_that_removed_other_lines_is_called_different() {
    let sb = Sandbox::new();
    sb.stub(
        r#"case "$*" in *--dry-run*) printf '%s\n' '{"changed":true,"dry_run":true,"files":[{"path":"/x/f","diff":"--- a\n+++ b\n@@ -1 +1 @@\n-a\n+b\n"}],"backups":[],"notes":[]}';; *) printf '%s\n' '{"changed":true,"dry_run":false,"files":[{"path":"/x/f","diff":"--- a\n+++ b\n@@ -1 +1 @@\n-z\n+b\n"}],"backups":["/x/backup"],"notes":[]}';; esac"#,
    );
    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "computer-use")));
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Tắt mục này")));
    assert_eq!(route(&h), Route::Turnoff);
    let t = texts(&frame(&mut h));
    assert!(t.iter().any(|s| s.contains("khác bản xem trước")), "{t:?}");
}

#[test]
fn turnoff_a_name_that_starts_with_a_dash_goes_after_double_dash() {
    let r = sample::loaded::Row {
        kind: "skill".into(),
        name: "-odd".into(),
        scope: "project".into(),
        ..Default::default()
    };
    assert_eq!(
        turnoff::command_text(&r, "project"),
        "kanban-kit disable skill --dry-run -- -odd"
    );
}

#[cfg(unix)]
#[test]
fn turnoff_a_note_the_preview_already_showed_does_not_keep_the_dialog_open() {
    let sb = Sandbox::new();
    sb.stub(
        r#"case "$*" in *--dry-run*) printf '%s\n' '{"changed":true,"dry_run":true,"files":[{"path":"/x/f","diff":"--- a\n+++ b\n@@ -1 +1 @@\n-a\n+b\n"}],"backups":[],"notes":["same note"]}';; *) printf '%s\n' '{"changed":true,"dry_run":false,"files":[{"path":"/x/f","diff":"--- a\n+++ b\n@@ -1 +1 @@\n-a\n+b\n"}],"backups":["/x/backup"],"notes":["same note"]}';; esac"#,
    );
    let mut h = harness(&sb.config(), Route::Loaded);
    let list = frame(&mut h);
    click(&mut h, center(&button_of(&list, "computer-use")));
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Tắt mục này")));
    assert_eq!(
        route(&h),
        Route::Loaded,
        "nothing new to read: the dialog closes"
    );
}
