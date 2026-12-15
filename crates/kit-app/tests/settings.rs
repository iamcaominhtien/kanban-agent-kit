//! The settings screen (KAK-38): board strings, visuals, element conformance, every control, the
//! atomic write, real data and the empty folder. Everything is headless: `egui_kittest` harnesses
//! and the binary's `--dump-text` / `--shot`; no window opens. The tests that read or write the
//! app's files run under a sandbox HOME (a temp folder), never the real `~/.claude*`.

mod common;

use common::*;
use kit_app::design_test;
use kit_app::sample;
use kit_app::screens::settings as screen;
use kit_app::state::{Route, Settings};
use kit_app::store;
use kit_app::widgets::record::Element;
use std::path::PathBuf;

fn t(list: &[Element]) -> Vec<String> {
    texts(list)
}

fn has(list: &[Element], s: &str) -> bool {
    t(list).iter().any(|x| x == s)
}

/// The four switches, top to bottom: the AI opt-in, the sandbox filter, the worktree grouping and
/// reduced motion.
fn switches(list: &[Element]) -> Vec<Element> {
    let mut v: Vec<Element> = list
        .iter()
        .filter(|e| e.kind == "switch")
        .cloned()
        .collect();
    v.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap());
    v
}

fn inputs(list: &[Element]) -> Vec<Element> {
    let mut v: Vec<Element> = list.iter().filter(|e| e.kind == "input").cloned().collect();
    v.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap());
    v
}

const AI: usize = 0;
const SANDBOX: usize = 1;
const GROUP: usize = 2;
const MOTION: usize = 3;
const LIMIT: usize = 0;
const WARNING: usize = 1;

fn on(e: &Element) -> bool {
    e.name.as_deref() == Some("on")
}

/// Click a field, type `s` (it replaces the old value) and press Enter.
fn type_in(h: &mut H, field: &Element, s: &str) {
    click(h, center(field));
    h.event(egui::Event::Text(s.to_string()));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Default::default(),
        });
        h.run_steps(2);
    }
}

fn kit_dir(sb: &Sandbox) -> PathBuf {
    store::dir_of(&sb.home)
}

fn settings_json(sb: &Sandbox) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(store::settings_path(&kit_dir(sb))).unwrap()).unwrap()
}

// ------------------------------------------------------------------------------------- strings

#[test]
fn settings_has_every_board_string() {
    let list = drawn(&sample_cfg(), Route::Settings);
    let missing = missing_strings("Settings", &list);
    assert!(missing.is_empty(), "board strings not drawn: {missing:?}");
}

#[test]
fn settings_dump_text_of_the_binary_has_every_board_string() {
    let o = app(&["--sample", "--screen", "Settings", "--dump-text"]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_lowercase();
    let lines: Vec<&str> = out.lines().collect();
    for s in board_strings("Settings") {
        assert!(lines.contains(&s.to_lowercase().as_str()), "missing {s:?}");
    }
}

// ------------------------------------------------------------------------- visuals and elements

#[test]
fn settings_draws_every_board_visual() {
    design_test::assert_draws_every_visual("Settings");
    let list = drawn(&sample_cfg(), Route::Settings);
    // the settings sticker next to the title, 44 px
    assert!(list
        .iter()
        .any(|e| e.kind == "icon" && e.name.as_deref() == Some("nav-settings") && e.w == 44.0));
    // four switches, two inputs and the index box, four cards
    assert_eq!(switches(&list).len(), 4);
    assert_eq!(inputs(&list).len(), 3);
    assert_eq!(kit_app::widgets::record::cards(&list).len(), 4);
    // the board has no animation of its own: reduced motion turns the shared ones off
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("design/source/Settings.dc.html"),
    )
    .expect("board source");
    assert!(src.contains(
        "@media (prefers-reduced-motion:reduce){.nb,.toggle,.toggle::after{transition:none}}"
    ));
}

#[test]
fn settings_matches_board_elements() {
    matches_board("Settings", Route::Settings);
}

// ------------------------------------------------------------------------------------ controls

#[test]
fn settings_limit_field_edits_the_limit_the_cli_shows_and_refuses_zero() {
    let sb = Sandbox::new();
    let mut h = harness(&sb.config(), Route::Settings);
    let list = frame(&mut h);
    assert!(has(&list, "25,000"), "{:?}", t(&list));
    type_in(&mut h, &inputs(&list)[LIMIT], "30000");
    let list = frame(&mut h);
    assert!(has(&list, "30,000"), "{:?}", t(&list));
    assert_eq!(store::load_limit(&kit_dir(&sb)), 30_000);
    // the CLI reads the same value
    let out = std::process::Command::new(real_kit())
        .args(["usage", "context", "--json", "--no-index"])
        .current_dir(&sb.project)
        .output()
        .expect("kanban-kit runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["limit"], 30_000, "{v}");
    // 0 is refused with a message and the old limit stays
    type_in(&mut h, &inputs(&list)[LIMIT], "0");
    let list = frame(&mut h);
    assert!(has(&list, "30,000"));
    assert!(
        t(&list).iter().any(|s| s.contains("lớn hơn 0")),
        "{:?}",
        t(&list)
    );
    assert_eq!(store::load_limit(&kit_dir(&sb)), 30_000);
    // not a number: refused too
    type_in(&mut h, &inputs(&list)[LIMIT], "abc");
    let list = frame(&mut h);
    assert!(t(&list).iter().any(|s| s.contains("Nhập số token")));
    assert_eq!(store::load_limit(&kit_dir(&sb)), 30_000);
}

#[test]
fn settings_limit_edit_under_sample_writes_nothing() {
    let mut h = harness(&sample_cfg(), Route::Settings);
    let list = frame(&mut h);
    type_in(&mut h, &inputs(&list)[LIMIT], "40000");
    let list = frame(&mut h);
    assert!(has(&list, "40,000"), "{:?}", t(&list));
}

#[test]
fn settings_warning_level_changes_when_the_start_context_pill_turns_amber() {
    use kit_app::screens::overview::{limit_pill_at, set_warning_percent, warning_percent};
    use kit_app::widgets::pill::Tone;
    // the words: neutral below the level, amber from it up to the limit, red over
    assert_eq!(limit_pill_at(20_000, 25_000, 90).1, Tone::Neutral);
    assert_eq!(limit_pill_at(22_500, 25_000, 90).1, Tone::Warning);
    assert_eq!(limit_pill_at(20_000, 25_000, 80).1, Tone::Warning);
    assert_eq!(limit_pill_at(25_000, 25_000, 90).1, Tone::Warning);
    assert_eq!(limit_pill_at(25_001, 25_000, 50).1, Tone::Danger);
    // end to end: edit the level on Settings, then look at the pill of Overview
    let mut h = harness(&sample_cfg(), Route::Settings);
    h.state_mut()
        .state
        .data
        .sample
        .as_mut()
        .unwrap()
        .overview
        .context = Some(sample::overview::Context {
        tokens: 20_000,
        limit: 25_000,
    });
    let list = frame(&mut h);
    type_in(&mut h, &inputs(&list)[WARNING], "70%");
    assert_eq!(h.state().state.settings.warning_percent, 70);
    h.state_mut().state.go(Route::Overview);
    let list = frame(&mut h);
    let pill = list
        .iter()
        .find(|e| e.kind == "pill" && e.text.as_deref() == Some("Dưới giới hạn"))
        .expect("the limit pill");
    assert_eq!(pill.fill, Some([255, 243, 204]), "amber at 70%: {pill:?}");
    h.state_mut().state.settings.warning_percent = 90;
    let list = frame(&mut h);
    let pill = list
        .iter()
        .find(|e| e.kind == "pill" && e.text.as_deref() == Some("Dưới giới hạn"))
        .unwrap();
    assert_eq!(pill.fill, Some([243, 236, 224]), "neutral at 90%: {pill:?}");
    assert_eq!(warning_percent(&h.ctx), 90);
    set_warning_percent(&h.ctx, 90);
}

#[test]
fn settings_warning_level_refuses_a_value_outside_1_to_100() {
    let sb = Sandbox::new();
    let mut h = harness(&sb.config(), Route::Settings);
    let list = frame(&mut h);
    for bad in ["0", "101", "x"] {
        type_in(&mut h, &inputs(&list)[WARNING], bad);
        let list = frame(&mut h);
        assert!(has(&list, "90%"), "{bad}: {:?}", t(&list));
        assert!(t(&list).iter().any(|s| s.contains("từ 1 đến 100")), "{bad}");
    }
    assert!(
        !store::settings_path(&kit_dir(&sb)).exists(),
        "nothing written"
    );
    type_in(&mut h, &inputs(&list)[WARNING], "75");
    let list = frame(&mut h);
    assert!(has(&list, "75%"));
    assert_eq!(settings_json(&sb)["warning_percent"], 75);
}

#[test]
fn settings_sandbox_switch_hides_or_shows_sandbox_sessions_everywhere() {
    use kit_app::screens::projects::real as projects_real;
    let sb = Sandbox::new();
    let mut h = harness(&sb.config(), Route::Settings);
    let list = frame(&mut h);
    assert!(on(&switches(&list)[SANDBOX]), "hidden by default");
    assert!(!h.state().state.filters.show_sandbox);
    click(&mut h, center(&switches(&list)[SANDBOX]));
    let list = frame(&mut h);
    assert!(!on(&switches(&list)[SANDBOX]));
    assert!(h.state().state.filters.show_sandbox, "off shows them");
    assert!(
        t(&list).iter().any(|s| s.starts_with("Đang hiện cả")),
        "{:?}",
        t(&list)
    );
    assert_eq!(settings_json(&sb)["sandbox_filter"], false);
    // the count of sessions the Projects screen reads changes by the sandbox fixture sessions
    let idx = kit_app::screens::usage::open_index(&kit_app::screens::usage::Source {
        projects: Some(FIXTURE.into()),
        index: None,
        no_index: true,
        include_sandbox: true,
    })
    .unwrap();
    let now = kit_app::screens::usage::now_iso();
    let rows = kit_usage::report::sessions(&idx, &now, kit_app::screens::usage::RUNNING_WINDOW_S);
    let sandbox = rows.iter().filter(|r| r.sandbox).count();
    assert!(sandbox >= 1, "the fixture has a sandbox session");
    let shown = |include| projects_real::from_index(&idx, &now, include).total_sessions();
    assert_eq!(shown(true) - shown(false), sandbox);
    assert_eq!(shown(true), rows.len());
    // and the other way: the screen's own count line, from the same sessions
    click(&mut h, center(&switches(&list)[SANDBOX]));
    let list = frame(&mut h);
    assert!(on(&switches(&list)[SANDBOX]));
    assert!(!h.state().state.filters.show_sandbox);
    let line = format!("Đang ẩn {sandbox} / {} phiên", rows.len());
    // the count is read on a thread: give it a moment
    let mut seen = false;
    for _ in 0..50 {
        if has(&frame(&mut h), &line) {
            seen = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    assert!(seen, "no line {line:?} in {:?}", t(&frame(&mut h)));
}

#[test]
fn settings_group_worktrees_switch_makes_projects_group_or_list_them() {
    use kit_app::screens::projects::real as projects_real;
    let sb = Sandbox::new();
    let mut h = harness(&sb.config(), Route::Settings);
    let list = frame(&mut h);
    assert!(on(&switches(&list)[GROUP]));
    click(&mut h, center(&switches(&list)[GROUP]));
    let list = frame(&mut h);
    assert!(!on(&switches(&list)[GROUP]));
    assert!(!h.state().state.settings.group_worktrees);
    assert_eq!(settings_json(&sb)["group_worktrees"], false);
    // the data: the shapes fixture has a repository with two worktrees
    let shapes = "../kit-usage/tests/fixtures/shapes/.claude/projects";
    let idx = kit_app::screens::usage::open_index(&kit_app::screens::usage::Source {
        projects: Some(shapes.into()),
        index: None,
        no_index: true,
        include_sandbox: true,
    })
    .unwrap();
    let now = kit_app::screens::usage::now_iso();
    let grouped = projects_real::from_index_with(&idx, &now, true, true);
    let listed = projects_real::from_index_with(&idx, &now, true, false);
    assert!(
        listed.projects.len() > grouped.projects.len(),
        "{} listed, {} grouped",
        listed.projects.len(),
        grouped.projects.len()
    );
    assert_eq!(listed.total_sessions(), grouped.total_sessions());
    assert!(listed.projects.iter().all(|p| p.worktrees.is_empty()));
    assert!(grouped.projects.iter().any(|p| !p.worktrees.is_empty()));
    // the screen: the pill and the worktree block follow the switch
    h.state_mut().state.go(Route::Projects);
    let list = frame(&mut h);
    assert!(has(&list, "⑂ Listed by folder"), "{:?}", t(&list));
    let mut s = harness(&sample_cfg(), Route::Projects);
    let list = frame(&mut s);
    assert!(has(&list, "⑂ Grouped by repository"));
    assert!(t(&list).iter().any(|x| x.contains("worktrees")));
    s.state_mut().state.settings.group_worktrees = false;
    let list = frame(&mut s);
    assert!(has(&list, "⑂ Listed by folder"));
    assert!(!t(&list).iter().any(|x| x.contains("worktrees")));
}

#[test]
fn settings_ai_opt_in_is_off_by_default_shows_the_note_and_runs_nothing() {
    let sb = Sandbox::new();
    let stub = {
        #[cfg(unix)]
        {
            Some(sb.stub("echo nothing"))
        }
        #[cfg(not(unix))]
        {
            None::<PathBuf>
        }
    };
    let mut h = harness(&sb.config(), Route::Settings);
    let list = frame(&mut h);
    assert!(!on(&switches(&list)[AI]), "off by default");
    assert!(!store::ai_settings(&kit_dir(&sb)).enabled);
    assert!(has(&list, screen_off_note()), "{:?}", t(&list));
    assert!(has(&list, "Chưa chạy lần nào"));
    click(&mut h, center(&switches(&list)[AI]));
    let list = frame(&mut h);
    assert!(on(&switches(&list)[AI]));
    // the opt-in is `AiSettings.enabled` of the usage store, not the app's settings.json
    assert!(store::ai_settings(&kit_dir(&sb)).enabled);
    assert!(!store::settings_path(&kit_dir(&sb)).exists());
    let usage: serde_json::Value =
        serde_json::from_slice(&std::fs::read(store::usage_settings_path(&kit_dir(&sb))).unwrap())
            .unwrap();
    assert_eq!(usage["ai_enabled"], true);
    // the cost note, and what is stored, in the real words
    assert!(has(&list, sample::settings::AI_NOTE), "{:?}", t(&list));
    assert!(t(&list)
        .iter()
        .any(|s| s.contains("chi phí ước tính trước")));
    // nothing ran: no labels were written and no command was started
    assert!(!kit_dir(&sb).join("ai-labels.json").exists());
    if stub.is_some() {
        assert!(sb.calls().is_empty(), "{:?}", sb.calls());
    }
    // and off again
    click(&mut h, center(&switches(&list)[AI]));
    let list = frame(&mut h);
    assert!(!on(&switches(&list)[AI]));
    assert!(!store::ai_settings(&kit_dir(&sb)).enabled);
}

fn screen_off_note() -> &'static str {
    sample::settings::AI_OFF_NOTE
}

#[test]
fn settings_the_ai_note_of_the_board_is_shown_only_under_sample() {
    let list = drawn(&sample_cfg(), Route::Settings);
    assert!(has(&list, sample::settings::BOARD_AI_NOTE));
    assert!(!has(&list, sample::settings::AI_NOTE));
    // the real text says what is stored: ids, labels, model, time
    for word in ["id phiên", "nhãn hài lòng", "model", "thời gian"] {
        assert!(sample::settings::AI_NOTE.contains(word), "{word}");
    }
}

#[test]
fn settings_reduce_motion_switch_stops_the_animations() {
    let sb = Sandbox::new();
    let mut h = harness(&sb.config(), Route::Settings);
    let list = frame(&mut h);
    assert!(!on(&switches(&list)[MOTION]));
    assert!(!kit_app::widgets::motion::reduced(&h.ctx));
    click(&mut h, center(&switches(&list)[MOTION]));
    let list = frame(&mut h);
    assert!(on(&switches(&list)[MOTION]));
    assert!(h.state().state.settings.reduce_motion);
    assert!(
        kit_app::widgets::motion::reduced(&h.ctx),
        "the animation setting"
    );
    assert_eq!(settings_json(&sb)["reduce_motion"], true);
}

#[test]
fn settings_price_table_button_shows_the_table_with_its_date() {
    let mut h = harness(&sample_cfg(), Route::Settings);
    let list = frame(&mut h);
    assert!(!has(&list, "Bảng giá model") || !t(&list).iter().any(|s| s.contains("Ghi cache 5p")));
    click(&mut h, center(&button(&list, "Xem")));
    let list = frame(&mut h);
    for p in kit_usage::report::PRICES {
        assert!(has(&list, p.prefix), "row {} in {:?}", p.prefix, t(&list));
    }
    assert!(
        t(&list)
            .iter()
            .any(|s| s.contains("Giá đọc ngày 2026-12-14")),
        "{:?}",
        t(&list)
    );
    assert!(has(&list, "Ghi cache 5p"));
    // closed by its button
    click(&mut h, center(&button(&list, "Đóng")));
    let list = frame(&mut h);
    assert!(!has(&list, "Ghi cache 5p"));
}

#[test]
fn settings_price_table_older_than_90_days_says_prices_dated_in_amber() {
    assert_eq!(
        screen::price_label("2026-12-14", "2026-12-15"),
        ("Cập nhật 12/2026".to_string(), false)
    );
    assert!(!screen::price_label("2026-12-14", "2027-03-13").1); // 89 days
    assert_eq!(
        screen::price_label("2026-12-14", "2027-03-14"),
        ("prices dated 2026-12-14".to_string(), true) // 90 days
    );
    let mut h = harness(&sample_cfg(), Route::Settings);
    h.state_mut()
        .state
        .data
        .sample
        .as_mut()
        .unwrap()
        .settings
        .today = "2027-06-01".into();
    let list = frame(&mut h);
    let b = button_like(&list, "prices dated 2026-12-14");
    assert_eq!(b.fill, Some([255, 216, 107]), "amber");
}

fn button_like(list: &[Element], label: &str) -> Element {
    list.iter()
        .find(|e| e.kind == "button" && e.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("no {label:?} in {:?}", t(list)))
        .clone()
}

#[test]
fn settings_index_path_is_text_under_sample_and_the_real_file_on_real_data() {
    let list = drawn(&sample_cfg(), Route::Settings);
    assert!(has(&list, "~/.claude/kanban-kit/index.db"));
    let sb = Sandbox::new();
    let cfg = kit_app::cli::Config {
        no_index: false,
        projects: Some(sb.home.join(".claude/projects")),
        ..sb.config()
    };
    std::fs::create_dir_all(sb.home.join(".claude/projects")).unwrap();
    let list = drawn(&cfg, Route::Settings);
    assert!(
        t(&list)
            .iter()
            .any(|s| s.ends_with("kanban-kit/usage-index.json")),
        "{:?}",
        t(&list)
    );
    // it is only shown: no write, and a click on it does nothing
    assert!(!sb.home.join(".claude/kanban-kit").exists());
    let mut h = harness(&cfg, Route::Settings);
    let list = frame(&mut h);
    click(&mut h, center(&inputs(&list)[2]));
    frame(&mut h);
    assert!(!sb.home.join(".claude/kanban-kit").exists());
    // with --no-index there is no file to show
    let list = drawn(&sb.config(), Route::Settings);
    assert!(t(&list).iter().any(|s| s.contains("--no-index")));
}

#[test]
fn settings_the_search_field_opens_the_palette() {
    let mut h = harness(&sample_cfg(), Route::Settings);
    click(&mut h, egui::pos2(400.0, 63.0));
    assert_eq!(route(&h), Route::Palette);
}

// ------------------------------------------------------------------- the file: edge cases and write

#[test]
fn settings_a_missing_file_gives_the_defaults_and_nothing_is_written() {
    let sb = Sandbox::new();
    let mut h = harness(&sb.config(), Route::Settings);
    let list = frame(&mut h);
    let s = &h.state().state.settings;
    assert_eq!(*s, Settings::default());
    assert!(has(&list, "90%"));
    assert!(!kit_dir(&sb).exists(), "nothing written until a change");
}

#[test]
fn settings_a_corrupt_file_is_named_the_defaults_stay_and_it_is_kept_before_a_write() {
    let sb = Sandbox::new();
    let dir = kit_dir(&sb);
    std::fs::create_dir_all(&dir).unwrap();
    let file = store::settings_path(&dir);
    std::fs::write(&file, b"{ broken").unwrap();
    let mut h = harness(&sb.config(), Route::Settings);
    let list = frame(&mut h);
    assert!(
        t(&list)
            .iter()
            .any(|s| s.contains("settings.json") && s.contains("mặc định")),
        "{:?}",
        t(&list)
    );
    assert_eq!(h.state().state.settings, Settings::default());
    assert_eq!(
        std::fs::read(&file).unwrap(),
        b"{ broken",
        "not touched by reading"
    );
    click(&mut h, center(&switches(&list)[MOTION]));
    frame(&mut h);
    assert_eq!(
        std::fs::read(dir.join("settings.json.bad")).unwrap(),
        b"{ broken",
        "the corrupt file is kept before it is replaced"
    );
    assert_eq!(settings_json(&sb)["reduce_motion"], true);
}

#[test]
fn settings_a_change_is_written_with_a_backup_of_the_previous_file() {
    let sb = Sandbox::new();
    let dir = kit_dir(&sb);
    let mut s = Settings::default();
    store::save_settings(&dir, &s).unwrap();
    let first = std::fs::read(store::settings_path(&dir)).unwrap();
    s.reduce_motion = true;
    store::save_settings(&dir, &s).unwrap();
    let bak = dir.join("settings.json.bak");
    assert_eq!(
        std::fs::read(&bak).unwrap(),
        first,
        "the previous file is the backup"
    );
    let v = settings_json(&sb);
    assert_eq!(v["reduce_motion"], true);
    assert_eq!(store::load_settings(&dir).settings, s);
}

#[test]
fn settings_a_write_that_fails_between_the_temp_file_and_the_rename_keeps_the_old_file() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let mut s = Settings::default();
    store::save_settings(dir, &s).unwrap();
    let old = std::fs::read(store::settings_path(dir)).unwrap();
    s.warning_percent = 33;
    let err = store::save_settings_with(dir, &s, &|| {
        Err(std::io::Error::other("injected: the disk went away"))
    })
    .unwrap_err();
    assert!(err.to_string().contains("injected"));
    assert_eq!(
        std::fs::read(store::settings_path(dir)).unwrap(),
        old,
        "the old settings.json is intact"
    );
    let left: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".tmp"))
        .collect();
    assert!(left.is_empty(), "no temp file is left: {left:?}");
    // and a normal change afterwards
    store::save_settings(dir, &s).unwrap();
    assert_eq!(store::load_settings(dir).settings.warning_percent, 33);
}

#[test]
fn settings_a_failed_write_is_said_on_the_screen_and_the_change_stays_in_memory() {
    let sb = Sandbox::new();
    let dir = kit_dir(&sb);
    // a file where the folder should be: the write cannot succeed
    std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
    std::fs::write(&dir, b"in the way").unwrap();
    let mut h = harness(&sb.config(), Route::Settings);
    let list = frame(&mut h);
    click(&mut h, center(&switches(&list)[MOTION]));
    let list = frame(&mut h);
    assert!(
        t(&list).iter().any(|s| s.starts_with("Không ghi được")),
        "{:?}",
        t(&list)
    );
    assert!(h.state().state.settings.reduce_motion);
}

// -------------------------------------------------------------------------------------- the words

#[test]
fn settings_numbers_are_written_and_read_the_way_the_board_does() {
    assert_eq!(screen::fmt_limit(25_000), "25,000");
    assert_eq!(screen::fmt_limit(999), "999");
    assert_eq!(screen::fmt_limit(1_250_000), "1,250,000");
    assert_eq!(screen::parse_number("25,000"), Some(25_000));
    assert_eq!(screen::parse_number(" 90% "), Some(90));
    assert_eq!(screen::parse_number("1 000"), Some(1000));
    assert_eq!(screen::parse_number("1,000,000"), Some(1_000_000));
    // a decimal point or a group that is not three digits is not a number (it would store 15)
    for bad in [
        "1.5", "0.9", "1,5", "12,34", "1,,000", "1,000.5", "1000,000",
    ] {
        assert_eq!(screen::parse_number(bad), None, "{bad}");
    }
    assert_eq!(screen::parse_number(""), None);
    assert_eq!(screen::parse_number("-5"), None);
    assert_eq!(screen::parse_number("1e5"), None);
    assert_eq!(screen::month_year("2026-12-14"), "12/2026");
}

#[test]
fn settings_the_theme_is_paper_cream_only() {
    let list = drawn(&sample_cfg(), Route::Settings);
    let b = button_like(&list, "Paper Cream");
    assert_eq!(b.fill, Some([255, 216, 107]));
    assert!(!t(&list).iter().any(|s| s.to_lowercase().contains("dark")));
}

#[test]
fn settings_the_window_has_a_minimum_size_so_it_cannot_shrink_under_1100() {
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs"),
    )
    .unwrap();
    assert!(src.contains("with_min_inner_size([1100.0, 700.0])"));
}

// -------------------------------------------------------------------------------------- real data

/// `kanban-kit usage report --json` totals for the fixture, as the CLI prints them.
fn cli_session_count(sb: &Sandbox, sandbox: bool) -> usize {
    let mut args = vec!["usage", "sessions", "--json", "--no-index", "--projects"];
    let fx = fixture_abs();
    args.push(&fx);
    if sandbox {
        args.push("--include-sandbox");
    }
    let out = std::process::Command::new(real_kit())
        .args(&args)
        .current_dir(&sb.project)
        .output()
        .expect("kanban-kit runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    v["sessions"].as_array().map_or(0, |a| a.len())
}

#[test]
fn settings_real_data_shows_the_numbers_of_the_cli() {
    let sb = Sandbox::new();
    let all = cli_session_count(&sb, true);
    let visible = cli_session_count(&sb, false);
    assert!(all > visible && visible > 0, "{all} {visible}");
    let mut h = harness(&sb.config(), Route::Settings);
    let want = format!("Đang ẩn {} / {all} phiên", all - visible);
    let mut seen = false;
    for _ in 0..60 {
        if has(&frame(&mut h), &want) {
            seen = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    assert!(seen, "no {want:?} in {:?}", t(&frame(&mut h)));
    let list = frame(&mut h);
    assert!(has(&list, "25,000"));
    assert!(!t(&list).iter().any(|s| s.contains("$-0.00") || s == "0"));
    assert!(!has(&list, "Sample data"));
}

#[test]
fn settings_real_data_picture_is_written_by_the_binary() {
    let sb = Sandbox::new();
    let dir = tempfile::tempdir().unwrap();
    let o = app(&[
        "--projects",
        FIXTURE,
        "--no-index",
        "--screen",
        "Settings",
        "--shot",
        dir.path().to_str().unwrap(),
    ]);
    if o.status.code() != Some(0) {
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(kit_app::shot::is_no_adapter(&err), "{err}");
    } else {
        assert!(dir.path().join("Settings.png").is_file());
        assert!(dir.path().join("Settings.layout.json").is_file());
    }
    let o = app(&[
        "--projects",
        FIXTURE,
        "--no-index",
        "--screen",
        "Settings",
        "--dump-text",
    ]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("Giới hạn start-context") && out.contains("25,000"),
        "{out}"
    );
    assert!(!out.contains("Sample data") && !out.contains("$-0.00"));
    // reading writes nothing
    assert!(!sb.home.join(".claude/kanban-kit").exists());
}

#[test]
fn settings_an_empty_folder_shows_the_state_not_zeros() {
    let sb = Sandbox::new();
    let empty = tempfile::tempdir().unwrap();
    let cfg = kit_app::cli::Config {
        projects: Some(empty.path().to_path_buf()),
        ..sb.config()
    };
    let mut h = harness(&cfg, Route::Settings);
    let mut seen = false;
    for _ in 0..60 {
        if has(&frame(&mut h), "Chưa có phiên nào") {
            seen = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    let list = frame(&mut h);
    assert!(seen, "{:?}", t(&list));
    assert!(!t(&list).iter().any(|s| s.contains("0 / 0") || s == "0"));
    assert_eq!(kit_app::widgets::record::cards(&list).len(), 4);
}

#[test]
fn settings_under_sample_no_control_writes_a_file() {
    let sb = Sandbox::new();
    let mut h = harness(&sample_cfg(), Route::Settings);
    let list = frame(&mut h);
    type_in(&mut h, &inputs(&list)[LIMIT], "40000");
    type_in(&mut h, &inputs(&list)[WARNING], "60");
    for i in [AI, SANDBOX, GROUP, MOTION] {
        let sw = switches(&frame(&mut h))[i].clone();
        click(&mut h, center(&sw));
    }
    frame(&mut h);
    assert!(!sb.home.join(".claude").join("kanban-kit").exists());
    assert!(!sb.home.join(".claude/kanban-kit/settings.json").exists());
}

#[test]
fn settings_leaving_a_field_unchanged_writes_nothing() {
    let sb = Sandbox::new();
    let mut h = harness(&sb.config(), Route::Settings);
    let list = frame(&mut h);
    type_in(&mut h, &inputs(&list)[WARNING], "90");
    type_in(&mut h, &inputs(&list)[LIMIT], "25,000");
    frame(&mut h);
    assert!(
        !kit_dir(&sb).exists(),
        "no file for an edit that changed nothing"
    );
}

#[test]
fn settings_the_sandbox_switch_follows_the_filter_in_use() {
    let sb = Sandbox::new();
    let mut h = harness(&sb.config(), Route::Settings);
    assert!(on(&switches(&frame(&mut h))[SANDBOX]));
    // another screen shows the sandbox sessions (the "show them" card of Projects)
    h.state_mut().state.filters.show_sandbox = true;
    let list = frame(&mut h);
    assert!(!on(&switches(&list)[SANDBOX]), "OFF while they are shown");
    assert!(t(&list).iter().any(|s| s.starts_with("Đang hiện cả")));
}

#[test]
fn settings_the_corrupt_file_message_goes_once_a_good_file_is_written() {
    let sb = Sandbox::new();
    let dir = kit_dir(&sb);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(store::settings_path(&dir), b"{ broken").unwrap();
    let mut h = harness(&sb.config(), Route::Settings);
    let list = frame(&mut h);
    assert!(t(&list).iter().any(|s| s.contains("không đọc được")));
    click(&mut h, center(&switches(&list)[MOTION]));
    let list = frame(&mut h);
    assert!(
        !t(&list).iter().any(|s| s.contains("không đọc được")),
        "{:?}",
        t(&list)
    );
}

#[test]
fn settings_looking_at_a_corrupt_run_store_writes_nothing() {
    let sb = Sandbox::new();
    let dir = kit_dir(&sb);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(store::runs_path(&dir), b"nope").unwrap();
    let list = drawn(&sb.config(), Route::Settings);
    assert!(has(&list, "25,000"));
    let names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        vec!["start-context-runs.json".to_string()],
        "{names:?}"
    );
}

#[test]
fn settings_a_listed_worktree_card_is_named_by_its_checkout_and_opens_its_repository() {
    use kit_app::screens::projects::{real as projects_real, repo_of_checkout};
    let shapes = "../kit-usage/tests/fixtures/shapes/.claude/projects";
    let idx = kit_app::screens::usage::open_index(&kit_app::screens::usage::Source {
        projects: Some(shapes.into()),
        index: None,
        no_index: true,
        include_sandbox: true,
    })
    .unwrap();
    let now = kit_app::screens::usage::now_iso();
    let listed = projects_real::from_index_with(&idx, &now, true, false);
    let wt: Vec<_> = listed
        .projects
        .iter()
        .filter(|p| repo_of_checkout(&p.key).is_some())
        .collect();
    assert!(
        wt.len() >= 2,
        "{:?}",
        listed.projects.iter().map(|p| &p.name).collect::<Vec<_>>()
    );
    for p in &wt {
        assert!(p.name.contains(" / "), "{}", p.name);
    }
    let names: std::collections::HashSet<_> = wt.iter().map(|p| p.name.clone()).collect();
    assert_eq!(
        names.len(),
        wt.len(),
        "the cards of one repository are told apart"
    );
    let repo = repo_of_checkout(&wt[0].key).unwrap();
    assert!(!repo.contains("/.claude/worktrees/"));
}

#[test]
fn settings_an_edit_left_by_changing_screen_is_dropped_and_the_box_shows_the_stored_value() {
    let sb = Sandbox::new();
    let mut h = harness(&sb.config(), Route::Settings);
    let list = frame(&mut h);
    click(&mut h, center(&inputs(&list)[LIMIT]));
    h.event(egui::Event::Text("30000".to_string()));
    h.run_steps(2);
    h.state_mut().state.go(Route::Overview);
    h.run_steps(6);
    h.state_mut().state.go(Route::Settings);
    let list = frame(&mut h);
    assert!(has(&list, "25,000"), "{:?}", t(&list));
    assert_eq!(store::load_limit(&kit_dir(&sb)), 25_000);
}

#[test]
fn settings_a_refusal_note_goes_after_a_later_write_succeeds() {
    let sb = Sandbox::new();
    let mut h = harness(&sb.config(), Route::Settings);
    let list = frame(&mut h);
    type_in(&mut h, &inputs(&list)[LIMIT], "0");
    assert!(t(&frame(&mut h)).iter().any(|s| s.contains("lớn hơn 0")));
    click(&mut h, center(&switches(&list)[MOTION]));
    let list = frame(&mut h);
    assert!(
        !t(&list).iter().any(|s| s.contains("lớn hơn 0")),
        "{:?}",
        t(&list)
    );
}

#[test]
fn settings_a_corrupt_usage_settings_file_is_kept_before_the_opt_in_replaces_it() {
    let d = tempfile::tempdir().unwrap();
    let f = store::usage_settings_path(d.path());
    std::fs::write(&f, br#"{"ai_enabled": true, "x":1"#).unwrap();
    store::set_ai_enabled(d.path(), false).unwrap();
    assert_eq!(
        std::fs::read(d.path().join("usage-settings.json.bad")).unwrap(),
        br#"{"ai_enabled": true, "x":1"#
    );
}
