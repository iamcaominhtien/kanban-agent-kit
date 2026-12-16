//! The States screen and the 12 states as real states (KAK-39): board strings, visuals, element
//! conformance, the controls, and one test per state that builds the condition on the screen that
//! owns it and checks the card's words against `design/strings/States.json`. Everything is
//! headless (`egui_kittest`, `--dump-text`, `--shot`); no window opens. Folders are temp folders;
//! nothing reads or writes the real `~/.claude*`.

mod common;

use common::*;
use kit_app::design_test;
use kit_app::screens::{insights, session};
use kit_app::state::Route;
use kit_app::widgets::record::{self, Element};
use kit_app::widgets::statecard::{self, Kind, Spec};
use std::path::{Path, PathBuf};

const FIXTURE_FILE: &str = "-fixture-plain/ad665187-feec-f587-07cc-351a12cd872e.jsonl";

fn t(list: &[Element]) -> Vec<String> {
    texts(list)
}

fn has(list: &[Element], s: &str) -> bool {
    t(list).iter().any(|x| x == s)
}

fn cfg_for(root: &Path) -> kit_app::cli::Config {
    kit_app::cli::Config {
        projects: Some(root.to_path_buf()),
        no_index: true,
        ..Default::default()
    }
}

/// The 12 board strings of the cards: every string of `States.json` after the page's own.
fn card_strings() -> Vec<String> {
    board_strings("States")
        .into_iter()
        .skip_while(|s| s != "Dự án trống")
        .collect()
}

/// A copy of the fixture transcript in a temp folder, made old so the session is not running.
fn old_projects() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("projects");
    let dst = root.join(FIXTURE_FILE);
    std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
    std::fs::copy(Path::new(FIXTURE).join(FIXTURE_FILE), &dst).unwrap();
    let f = std::fs::OpenOptions::new().write(true).open(&dst).unwrap();
    f.set_modified(
        std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000),
    )
    .unwrap();
    (d, root)
}

/// Draw `spec` as a notice and give back what it recorded.
fn notice_texts(spec: &Spec) -> Vec<String> {
    let list = kit_app::testing::record_ui(|ui| {
        let content = egui::Rect::from_min_size(egui::pos2(234.0, 94.0), egui::vec2(1204.0, 714.0));
        statecard::notice(ui, content, spec, 0);
    });
    texts(&list)
}

/// Every string of the board for the card of `kind` is among `got`.
fn assert_card(kind: Kind, got: &[String]) {
    let spec = Spec::board(kind);
    for s in [spec.title.as_str(), spec.body.as_str()] {
        if !s.is_empty() {
            assert!(got.contains(&s.to_string()), "{s:?} not in {got:?}");
        }
    }
    assert!(card_strings().contains(&spec.title), "{:?}", spec.title);
}

// ------------------------------------------------------------------- strings, visuals, elements

#[test]
fn states_has_every_board_string() {
    let list = drawn(&sample_cfg(), Route::States);
    let missing = missing_strings("States", &list);
    assert!(missing.is_empty(), "board strings not drawn: {missing:?}");
}

#[test]
fn states_dump_text_of_the_binary_has_every_board_string() {
    let o = app(&["--sample", "--screen", "States", "--dump-text"]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_lowercase();
    let lines: Vec<&str> = out.lines().collect();
    for s in board_strings("States") {
        assert!(lines.contains(&s.to_lowercase().as_str()), "missing {s:?}");
    }
}

#[test]
fn states_draws_every_board_visual() {
    design_test::assert_draws_every_visual("States");
    let list = drawn(&sample_cfg(), Route::States);
    assert_eq!(record::cards(&list).len(), 12);
    // the animations of the board's stylesheet, with its durations, and reduced motion
    for class in [
        "nb-dots", "nb-gauge", "nb-hand", "nb-live1", "nb-live2", "nb-rays", "nb-sway",
    ] {
        assert!(kit_app::widgets::anim::of(class).is_some(), "{class}");
    }
    // the loading meter grows with nb-grow
    assert!(list.iter().any(|e| e.kind == "meter"));
}

#[test]
fn states_matches_board_elements() {
    matches_board("States", Route::States);
}

// ------------------------------------------------------------------------------------ controls

#[test]
fn states_the_search_field_opens_the_palette() {
    let mut h = harness(&sample_cfg(), Route::States);
    click(&mut h, egui::pos2(400.0, 63.0));
    assert_eq!(route(&h), Route::Palette);
}

#[test]
fn states_the_open_settings_button_goes_to_settings() {
    let mut h = harness(&sample_cfg(), Route::States);
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Mở Settings")));
    assert_eq!(route(&h), Route::Settings);
}

#[test]
fn states_the_clear_filter_button_shows_every_session_again() {
    let mut h = harness(&sample_cfg(), Route::States);
    h.state_mut().state.filters.sessions_chips = vec![false, false, true];
    h.state_mut().state.filters.project = Some("docs-site".into());
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Xóa bộ lọc để xem lại")));
    let f = &h.state().state.filters;
    assert_eq!(f.sessions_chips, vec![true, false, false]);
    assert_eq!(f.project, None);
}

// ----------------------------------------------------- the 12 states as real states (criterion 10)

#[test]
fn state_01_empty_project_is_drawn_by_usage_on_an_empty_folder() {
    let empty = tempfile::tempdir().unwrap();
    let mut h = harness(&cfg_for(empty.path()), Route::Usage);
    let list = frame(&mut h);
    assert_card(Kind::EmptyProject, &t(&list));
}

#[test]
fn state_02_loading_shows_the_real_size_and_a_meter_that_fills() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("projects/p");
    std::fs::create_dir_all(&root).unwrap();
    // 2 MB in two files: the size on screen is read from the files, not a number in the code
    std::fs::write(root.join("a.jsonl"), vec![b'x'; 1_000_000]).unwrap();
    std::fs::write(root.join("b.jsonl"), vec![b'y'; 1_000_000]).unwrap();
    let mut h = harness(&cfg_for(&d.path().join("projects")), Route::States);
    let mut list = frame(&mut h);
    for _ in 0..200 {
        if has(&list, "2.0 / 2.0 MB (100%) · các màn khác vẫn dùng được") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        list = frame(&mut h);
    }
    assert!(has(&list, "Đang tải 2.0 MB"), "{:?}", t(&list));
    assert!(has(
        &list,
        "2.0 / 2.0 MB (100%) · các màn khác vẫn dùng được"
    ));
    let m = list.iter().find(|e| e.kind == "meter").expect("the meter");
    assert_eq!(m.w, 233.0);
}

#[test]
fn state_02_loading_is_partial_while_the_scan_runs() {
    let s = Spec::loading(50 * statecard::MB, 200 * statecard::MB);
    assert_eq!(s.title, "Đang tải 200 MB");
    assert_eq!(s.body, "50 / 200 MB (25%) · các màn khác vẫn dùng được");
    assert_eq!(s.extra, statecard::Extra::Meter(0.25));
}

#[cfg(unix)]
#[test]
fn state_03_log_unreadable_names_the_folder_and_what_to_do() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let locked = dir.path().join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let can_read = std::fs::read_dir(&locked).is_ok();
    let mut h = harness(&cfg_for(&locked), Route::Usage);
    let list = frame(&mut h);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    if can_read {
        return; // running as a user that can read anything: nothing to check
    }
    let got = t(&list);
    assert!(got.contains(&"Không thể đọc log".to_string()), "{got:?}");
    assert!(
        got.contains(&"Thiếu quyền đọc . Cấp quyền rồi thử lại.".to_string()),
        "{got:?}"
    );
    assert!(got.contains(&"…/locked".to_string()), "{got:?}");
    assert!(has(&list, "Thử lại"));
}

#[test]
fn state_04_not_recorded_is_drawn_for_a_session_without_line_counts() {
    let d = session::Detail {
        id: "3f9a21aa-0000-0000-0000-000000000000".into(),
        version: Some("2.1.181".into()),
        lines: None,
        status: Some(kit_app::screens::sessions::Status::Done),
        ..Default::default()
    };
    let specs = session::notices(&d);
    assert_eq!(specs.len(), 1);
    let got = notice_texts(&specs[0]);
    assert_card(Kind::NotRecorded, &got);
    assert!(got.contains(&"not recorded in v2.1.181".to_string()));
}

#[test]
fn state_05_over_limit_is_drawn_by_context_when_a_run_is_over() {
    let sb = Sandbox::new();
    let mut store = kit_usage::runs::RunStore::default();
    store.add("2026-12-12T09:00:00Z", "Run 1", 27_900, "measured", vec![]);
    let path = kit_app::store::runs_path(&kit_app::store::dir_of(&sb.home));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    store.save(&path).unwrap();
    let mut h = harness_in(&sb.config(), Route::Context, Some(sb.home.clone()));
    let list = frame(&mut h);
    let got = t(&list);
    assert!(got.contains(&"Vượt giới hạn".to_string()), "{got:?}");
    assert!(got.contains(&"27.9k / 25k (+2.9k)".to_string()), "{got:?}");
}

#[test]
fn state_06_pending_cost_names_the_running_session() {
    let d = session::Detail {
        id: "3f9a21aa-0000-0000-0000-000000000000".into(),
        status: Some(kit_app::screens::sessions::Status::Running),
        estimate: Some(2.41),
        ..Default::default()
    };
    let specs = session::notices(&d);
    let got = notice_texts(&specs[0]);
    assert_card(Kind::PendingCost, &got);
}

#[test]
fn state_07_filter_hides_all_is_drawn_by_sessions_with_the_filter_named() {
    let (d, root) = old_projects();
    let mut h = harness(&cfg_for(&root), Route::Sessions);
    h.state_mut().state.filters.sessions_chips = vec![false, true, false];
    let list = frame(&mut h);
    let got = t(&list);
    assert!(got.contains(&"Không khớp bộ lọc".to_string()), "{got:?}");
    assert!(
        got.iter()
            .any(|s| s.contains("phiên, không phiên nào khớp \"Đang chạy\".")),
        "{got:?}"
    );
    assert!(has(&list, "Xóa bộ lọc để xem lại"));
    drop(d);
}

#[test]
fn state_08_hook_failed_is_drawn_for_a_session_with_a_failed_hook() {
    let d = session::Detail {
        id: "3f9a21aa-0000-0000-0000-000000000000".into(),
        status: Some(kit_app::screens::sessions::Status::Done),
        lines: Some((1, 1)),
        events: vec![session::EventPill {
            kind: session::EventKind::HookFailed,
            label: "PostToolUse · lint".into(),
        }],
        ..Default::default()
    };
    let specs = session::notices(&d);
    let got = notice_texts(&specs[0]);
    assert!(got.contains(&"Hook thất bại".to_string()), "{got:?}");
    assert!(got.contains(&"PostToolUse · lint".to_string()), "{got:?}");
    assert!(got.iter().any(|s| s.starts_with("exit code")), "{got:?}");
}

#[test]
fn state_09_insights_with_ai_off_is_drawn_by_insights() {
    let d = kit_app::sample::insights::Data {
        sessions: 112,
        ai: Some(kit_app::sample::insights::Ai::Off),
        ..Default::default()
    };
    let spec = insights::ai_state(&d).expect("AI off is a state");
    assert_card(Kind::AiOff, &notice_texts(&spec));
}

#[test]
fn state_10_no_ai_label_counts_the_sessions_without_one() {
    use kit_app::sample::insights::{Ai, Data, Labels};
    let d = Data {
        sessions: 112,
        ai: Some(Ai::Labels(Box::new(Labels {
            labelled: 88,
            ..Default::default()
        }))),
        ..Default::default()
    };
    let spec = insights::ai_state(&d).expect("unlabelled sessions are a state");
    assert_card(Kind::NoLabels, &notice_texts(&spec));
}

#[test]
fn state_11_turned_off_waits_for_a_rescan_on_loaded() {
    let sb = Sandbox::new();
    let mut h = harness_in(&sb.config(), Route::Loaded, Some(sb.home.clone()));
    let list = frame(&mut h);
    assert!(!has(&list, "Đã tắt, chờ quét lại"));
    // turn the MCP server off through the dialog, as a user does
    let name = list
        .iter()
        .find(|e| e.text.as_deref() == Some("computer-use"))
        .expect("the row");
    let on_row = turn_off_buttons(&list)
        .into_iter()
        .min_by(|a, b| {
            (a.y - name.y)
                .abs()
                .partial_cmp(&(b.y - name.y).abs())
                .unwrap()
        })
        .unwrap();
    click(&mut h, center(&on_row));
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Tắt mục này")));
    if route(&h) == Route::Turnoff {
        // a running Claude Code makes the command warn: the dialog stays until it is closed
        let list = frame(&mut h);
        click(&mut h, center(&button(&list, "Đóng")));
    }
    assert_eq!(route(&h), Route::Loaded);
    let got = t(&frame(&mut h));
    assert!(got.contains(&"Đã tắt, chờ quét lại".to_string()), "{got:?}");
    assert!(
        got.iter().any(|s| s.starts_with("Start context ")
            && s.ends_with(" là số dự kiến. Số đo thật cập nhật ở lần quét sau lượt đầu tiên.")),
        "{got:?}"
    );
}

#[test]
fn state_12_no_running_session_is_drawn_by_live_on_an_empty_folder() {
    let empty = tempfile::tempdir().unwrap();
    let mut h = harness(&cfg_for(empty.path()), Route::Live);
    let list = frame(&mut h);
    assert_card(Kind::NoRunning, &t(&list));
}

// ----------------------------------------------------------------------- real data (criteria 4, 5)

#[test]
fn states_binary_on_the_fixture_exits_0_and_names_the_fixture_size() {
    let o = app(&[
        "--projects",
        &fixture_abs(),
        "--no-index",
        "--screen",
        "States",
        "--dump-text",
    ]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(!out.contains("$-0.00") && !out.contains("Err(") && !out.contains("panicked"));
    assert!(!out.contains("Sample data"));
    // the size is the sum of the transcript files, in KB (under 1 MB) or MB
    let mut bytes = 0u64;
    let mut stack = vec![PathBuf::from(FIXTURE)];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "jsonl") {
                bytes += std::fs::metadata(&p).unwrap().len();
            }
        }
    }
    let want = if bytes < 1_000_000 {
        format!("Đang tải {} KB", (bytes as f64 / 1000.0).round())
    } else if bytes < 10_000_000 {
        format!("Đang tải {:.1} MB", bytes as f64 / 1e6)
    } else {
        format!("Đang tải {:.0} MB", bytes as f64 / 1e6)
    };
    assert!(out.lines().any(|l| l == want), "{want}: {out}");
}

#[test]
fn states_binary_on_an_empty_folder_shows_the_empty_project_card() {
    let empty = tempfile::tempdir().unwrap();
    let o = app(&[
        "--projects",
        empty.path().to_str().unwrap(),
        "--no-index",
        "--screen",
        "Usage",
        "--dump-text",
    ]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(out.lines().any(|l| l == "Dự án trống"), "{out}");
    assert!(
        out.lines().any(|l| l.starts_with("Chưa có phiên nào.")),
        "{out}"
    );
}

#[test]
fn states_shot_on_an_empty_folder_writes_a_picture() {
    let empty = tempfile::tempdir().unwrap();
    let shots = tempfile::tempdir().unwrap();
    let o = app(&[
        "--projects",
        empty.path().to_str().unwrap(),
        "--no-index",
        "--screen",
        "States",
        "--shot",
        shots.path().to_str().unwrap(),
    ]);
    let err = String::from_utf8_lossy(&o.stderr).to_lowercase();
    if o.status.code() != Some(0) && err.contains("adapter") {
        return; // no GPU on this machine: the picture is checked where there is one
    }
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(shots.path().join("States.png").is_file());
}

#[test]
fn states_an_empty_folder_has_no_loading_card_with_a_bare_zero() {
    let empty = tempfile::tempdir().unwrap();
    let mut h = harness(&cfg_for(empty.path()), Route::States);
    let mut list = frame(&mut h);
    for _ in 0..50 {
        if has(&list, "Chưa có gì để tải") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        list = frame(&mut h);
    }
    assert!(has(&list, "Chưa có gì để tải"), "{:?}", t(&list));
    assert!(!t(&list).iter().any(|s| s.contains("0 / 0")));
}
