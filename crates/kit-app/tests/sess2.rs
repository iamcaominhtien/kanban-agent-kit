//! The Session page v2 and the Agent page: the ten boards through the real binary (`--dump-text`,
//! `--shot`: no window opens), element conformance against each board, and the interactions with
//! `egui_kittest` (hover, click, drag, toggle, query, chips, debug switch).

use kit_app::design_test;
use kit_app::state::Route;
use kit_app::testing;
use kit_app::widgets::record::{self, Element};
use std::path::Path;
use std::process::{Command, Output};

const BOARDS: [&str; 10] = [
    "SessionV2",
    "SessionV2Token",
    "Agent",
    "AgentIdle",
    "SessionNone",
    "LogFiltered",
    "LogExpanded",
    "LogEmpty",
    "LogDebug",
    "LogLoading",
];

fn app(args: &[&str]) -> Output {
    assert!(
        args.iter().any(|a| matches!(*a, "--dump-text" | "--shot")),
        "refusing to start the app without a headless flag (it would open a window): {args:?}"
    );
    Command::new(env!("CARGO_BIN_EXE_kanban-kit-app"))
        .args(args)
        .output()
        .expect("the binary runs")
}

fn no_gpu(o: &Output) -> bool {
    o.status.code() != Some(0)
        && String::from_utf8_lossy(&o.stderr)
            .to_lowercase()
            .contains("adapter")
}

fn board_strings(name: &str) -> Vec<String> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("design/strings")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn every_board_string_is_drawn_on_every_board() {
    for name in BOARDS {
        let o = app(&["--sample", "--screen", name, "--dump-text"]);
        assert_eq!(
            o.status.code(),
            Some(0),
            "{name}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        let have: Vec<String> = String::from_utf8_lossy(&o.stdout)
            .lines()
            .map(|l| l.to_lowercase())
            .collect();
        let missing: Vec<String> = board_strings(name)
            .into_iter()
            .filter(|s| !have.contains(&s.to_lowercase()))
            .collect();
        assert!(
            missing.is_empty(),
            "{name}: board strings missing from --dump-text: {missing:?}"
        );
    }
}

#[test]
fn every_board_matches_at_least_95_percent_of_its_elements() {
    for name in BOARDS {
        design_test::assert_matches_board(name);
    }
}

#[test]
fn every_board_draws_every_visual_of_its_inventory() {
    for name in BOARDS {
        design_test::assert_draws_every_visual(name);
    }
}

#[test]
fn every_board_writes_its_picture_layout_and_elements() {
    let dir = tempfile::tempdir().unwrap();
    for name in BOARDS {
        let o = app(&[
            "--sample",
            "--screen",
            name,
            "--shot",
            dir.path().to_str().unwrap(),
        ]);
        if no_gpu(&o) {
            return;
        }
        assert_eq!(
            o.status.code(),
            Some(0),
            "{name}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        for ext in ["png", "layout.json", "elements.json"] {
            assert!(
                dir.path().join(format!("{name}.{ext}")).is_file(),
                "{name}.{ext}"
            );
        }
    }
}

#[test]
fn a_name_that_is_no_board_is_a_usage_error_that_lists_the_boards() {
    let o = app(&["--sample", "--screen", "Nope", "--dump-text"]);
    assert_eq!(o.status.code(), Some(2));
    let e = String::from_utf8_lossy(&o.stderr);
    for n in BOARDS {
        assert!(e.contains(n), "{n}");
    }
}

// ---------------------------------------------------------------- interactions

fn frame(h: &mut egui_kittest::Harness<'_, kit_app::app::App>) -> Vec<Element> {
    h.run();
    let l = record::take();
    record::begin();
    l
}

fn centre(e: &Element) -> egui::Pos2 {
    egui::pos2(e.x + e.w / 2.0, e.y + e.h / 2.0)
}

fn find<'a>(l: &'a [Element], text: &str) -> &'a Element {
    l.iter()
        .find(|e| e.text.as_deref() == Some(text))
        .unwrap_or_else(|| panic!("no element with the text {text:?}"))
}

fn has(l: &[Element], text: &str) -> bool {
    l.iter().any(|e| e.text.as_deref() == Some(text))
}

fn session() -> egui_kittest::Harness<'static, kit_app::app::App> {
    let mut h = testing::app_harness(Route::Session);
    h.run();
    record::begin();
    h
}

#[test]
fn hovering_a_lane_shows_the_266_px_card_at_the_pointer() {
    let mut h = session();
    let l = frame(&mut h);
    let lane = find(&l, "kk-tester-execute");
    // the whole lane is the target: the pointer is far to the right of the name
    let p = egui::pos2(lane.x + 500.0, lane.y + 10.0);
    h.event(egui::Event::PointerMoved(p));
    let l = frame(&mut h);
    let card = l
        .iter()
        .find(|e| e.kind == "card" && (e.w - 266.0).abs() < 0.5)
        .unwrap_or_else(|| {
            panic!(
                "the hover card; cards: {:?}",
                l.iter()
                    .filter(|e| e.kind == "card")
                    .map(|e| (e.x, e.y, e.w, e.h))
                    .collect::<Vec<_>>()
            )
        });
    assert!(
        (card.x - (p.x + 12.0)).abs() < 1.5 && (card.y - (p.y + 14.0)).abs() < 1.5,
        "{card:?} for {p:?}"
    );
    assert!(has(&l, "Bắt đầu") && has(&l, "Tool calls"));
    // leaving the lanes hides it
    h.event(egui::Event::PointerMoved(egui::pos2(700.0, 700.0)));
    let l = frame(&mut h);
    assert!(!l
        .iter()
        .any(|e| e.kind == "card" && (e.w - 266.0).abs() < 0.5));
}

#[test]
fn the_hover_card_flips_to_the_other_side_of_the_pointer_at_the_window_edges() {
    testing::with_ui(|ui| {
        let screen = ui.ctx().content_rect();
        let flip = kit_app::screens::sess2::timeline::flip;
        // room on both sides: right and below the pointer
        let p = egui::pos2(100.0, 100.0);
        assert_eq!(flip(ui, p), egui::pos2(112.0, 114.0));
        // at the right edge: left of the pointer
        let p = egui::pos2(screen.max.x - 50.0, 100.0);
        let f = flip(ui, p);
        assert!(f.x + 266.0 <= p.x && f.y > p.y, "{f:?}");
        // at the bottom edge: above the pointer
        let p = egui::pos2(100.0, screen.max.y - 30.0);
        let f = flip(ui, p);
        assert!(f.y + 106.0 <= p.y && f.x > p.x, "{f:?}");
        // in the corner: both
        let p = egui::pos2(screen.max.x - 5.0, screen.max.y - 5.0);
        let f = flip(ui, p);
        assert!(f.x + 266.0 <= p.x && f.y + 106.0 <= p.y, "{f:?}");
    });
}

#[test]
fn clicking_an_agent_opens_the_agent_page_and_the_breadcrumb_goes_back() {
    let mut h = session();
    let l = frame(&mut h);
    testing::click(&mut h, centre(find(&l, "kk-tester-execute")));
    assert_eq!(h.state().state.route, Route::Agent);
    let l = frame(&mut h);
    assert!(
        has(&l, "KK-TESTER-EXECUTE") || has(&l, "kk-tester-execute"),
        "{:?}",
        record::all_texts(&l)
    );
    assert!(has(&l, "Tool calls") && has(&l, "Activity timeline"));
    // the breadcrumb: the session id goes back to the Session page
    let id = l
        .iter()
        .find(|e| e.text.as_deref() == Some("bb4592") && e.y < 140.0)
        .expect("the id in the breadcrumb");
    testing::click(&mut h, centre(id));
    assert_eq!(h.state().state.route, Route::Session);
    // and "Lịch sử phiên" goes to the list
    let l = frame(&mut h);
    testing::click(&mut h, centre(find(&l, "← Lịch sử phiên")));
    assert_eq!(h.state().state.route, Route::Sessions);
}

#[test]
fn the_page_of_a_running_lane_says_it_is_running() {
    let mut h = session();
    let l = frame(&mut h);
    // the last lane of the board is the running kk-advisor
    let last = l
        .iter()
        .filter(|e| e.kind == "text" && e.text.as_deref() == Some("kk-advisor") && e.x < 400.0)
        .max_by(|a, b| a.y.partial_cmp(&b.y).unwrap())
        .expect("the lane")
        .clone();
    testing::click(&mut h, centre(&last));
    assert_eq!(h.state().state.route, Route::Agent);
    let l = frame(&mut h);
    assert!(has(&l, "Đang chạy"), "{:?}", record::all_texts(&l));
}

#[test]
fn dragging_on_the_timeline_selects_a_range_and_a_double_click_resets_it() {
    let mut h = session();
    let l = frame(&mut h);
    let lane = find(&l, "general-purpose");
    let y = lane.y + 10.0;
    assert!(!l
        .iter()
        .any(|e| e.text.as_deref().is_some_and(|t| t.starts_with("khoảng "))));
    // drag from right to left: the same range as left to right
    for (a, b) in [(560.0, 640.0), (640.0, 560.0)] {
        h.event(egui::Event::PointerMoved(egui::pos2(a, y)));
        h.run();
        let ev = |pressed| egui::Event::PointerButton {
            pos: egui::pos2(a, y),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        h.event(ev(true));
        h.run();
        h.event(egui::Event::PointerMoved(egui::pos2((a + b) / 2.0, y)));
        h.run();
        h.event(egui::Event::PointerMoved(egui::pos2(b, y)));
        h.run();
        h.event(egui::Event::PointerButton {
            pos: egui::pos2(b, y),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        });
        let l = frame(&mut h);
        assert!(
            l.iter()
                .any(|e| e.text.as_deref().is_some_and(|t| t.starts_with("khoảng "))),
            "after the drag {a}->{b}"
        );
        // double-click resets
        let p = egui::pos2(480.0, y);
        testing::click(&mut h, p);
        testing::click(&mut h, p);
        let l = frame(&mut h);
        let _ = l;
        reset_range_by_double_click(&mut h, y);
        let l = frame(&mut h);
        assert!(
            !l.iter()
                .any(|e| e.text.as_deref().is_some_and(|t| t.starts_with("khoảng "))),
            "after the reset"
        );
    }
}

fn reset_range_by_double_click(h: &mut egui_kittest::Harness<'_, kit_app::app::App>, y: f32) {
    let p = egui::pos2(480.0, y);
    h.event(egui::Event::PointerMoved(p));
    h.run();
    for _ in 0..2 {
        let ev = |pressed| egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        h.event(ev(true));
        h.event(ev(false));
    }
    h.run();
}

#[test]
fn the_time_and_token_toggle_changes_the_scale_and_back() {
    let mut h = session();
    let l = frame(&mut h);
    assert!(has(&l, "Time") && !has(&l, "Thời lượng"));
    let token = l
        .iter()
        .filter(|e| e.text.as_deref() == Some("Token"))
        .min_by(|a, b| a.y.partial_cmp(&b.y).unwrap())
        .unwrap()
        .clone();
    testing::click(&mut h, centre(&token));
    let l = frame(&mut h);
    assert!(has(&l, "Thời lượng"), "{:?}", record::all_texts(&l));
    assert!(record::all_texts(&l)
        .iter()
        .any(|t| t.starts_with("main · ") && t.ends_with("ngoài thang đo")));
    // twice more: back to Time and to Token again
    let time = l
        .iter()
        .filter(|e| e.text.as_deref() == Some("Time"))
        .min_by(|a, b| a.y.partial_cmp(&b.y).unwrap())
        .unwrap()
        .clone();
    testing::click(&mut h, centre(&time));
    let l = frame(&mut h);
    assert!(!has(&l, "Thời lượng"));
}

fn type_query(h: &mut egui_kittest::Harness<'_, kit_app::app::App>, text: &str) {
    let l = frame(h);
    let q = l
        .iter()
        .find(|e| e.kind == "input" && e.name.as_deref() == Some("query"))
        .expect("the query box")
        .clone();
    testing::click(h, centre(&q));
    // clear what is there, then type
    h.event(egui::Event::Key {
        key: egui::Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    });
    h.run();
    h.event(egui::Event::Text(text.to_string()));
    h.run();
}

#[test]
fn typing_a_query_filters_rows_a_chip_click_adds_a_term_and_a_bad_query_keeps_the_result() {
    let mut h = session();
    type_query(&mut h, "level:warning");
    let l = frame(&mut h);
    let rows = record::all_texts(&l);
    assert!(
        rows.iter().any(|t| t.starts_with("Bash exit 1")),
        "{rows:?}"
    );
    assert!(
        !rows.iter().any(|t| t.starts_with("Mình đọc session.rs")),
        "{rows:?}"
    );
    // a chip for the term is shown
    assert!(has(&l, "level: warning"));
    // a malformed query: the message shows, the rows stay as they were
    type_query(&mut h, "level:loud");
    let l = frame(&mut h);
    let texts = record::all_texts(&l);
    assert!(
        texts.iter().any(|t| t.contains("level:loud không có")),
        "{texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.starts_with("Bash exit 1")),
        "the previous result is kept"
    );
    // fixing it again works (wrong order: bad first, then good)
    type_query(&mut h, "level:error");
    let l = frame(&mut h);
    let texts = record::all_texts(&l);
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with("Edit: File has not been read")),
        "{texts:?}"
    );
    assert!(!texts.iter().any(|t| t.starts_with("Bash exit 1")));
    // clicking the x of the chip clears the term
    let chip = find(&l, "level: error").clone();
    testing::click(
        &mut h,
        egui::pos2(chip.x + chip.w - 8.0, chip.y + chip.h / 2.0),
    );
    let l = frame(&mut h);
    assert!(!has(&l, "level: error"));
}

#[test]
fn a_query_with_no_result_shows_the_empty_state_and_its_buttons_clear_the_filter() {
    let mut h = session();
    type_query(&mut h, "zzzqqq");
    let l = frame(&mut h);
    assert!(
        has(&l, "Không có sự kiện nào khớp"),
        "{:?}",
        record::all_texts(&l)
    );
    assert!(has(&l, "Xoá bộ lọc") && has(&l, "Xoá toàn bộ lọc"));
    // "Xoá toàn bộ lọc" clears the query and the range: the rows are back
    let all = find(&l, "Xoá toàn bộ lọc").clone();
    testing::click(&mut h, centre(&all));
    let l = frame(&mut h);
    assert!(!has(&l, "Không có sự kiện nào khớp"));
    assert!(
        record::all_texts(&l)
            .iter()
            .any(|t| t.starts_with("Bash exit 1"))
            || record::all_texts(&l)
                .iter()
                .any(|t| t.starts_with("Mình đọc"))
    );
    assert!(
        !record::all_texts(&l)
            .iter()
            .any(|t| t.starts_with("khoảng ")),
        "the range is cleared too"
    );
}

#[test]
fn a_zero_width_drag_selects_nothing_and_a_drag_past_the_axis_end_is_clamped() {
    let mut h = session();
    let l = frame(&mut h);
    let y = find(&l, "general-purpose").y + 10.0;
    let has_range = |l: &[Element]| {
        l.iter()
            .any(|e| e.text.as_deref().is_some_and(|t| t.starts_with("khoảng ")))
    };
    let ev = |p: egui::Pos2, pressed| egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    // a drag from inside the axis to far beyond its right end (the board starts with a range: it is replaced)
    let (a, b) = (egui::pos2(560.0, y), egui::pos2(1000.0, y));
    h.event(egui::Event::PointerMoved(a));
    h.run();
    h.event(ev(a, true));
    h.run();
    h.event(egui::Event::PointerMoved(egui::pos2((a.x + b.x) / 2.0, y)));
    h.run();
    h.event(egui::Event::PointerMoved(b));
    h.run();
    h.event(ev(b, false));
    let l = frame(&mut h);
    let chip = l
        .iter()
        .filter_map(|e| e.text.clone())
        .find(|t| t.starts_with("khoảng "))
        .expect("a range chip");
    // the range ends at the end of the axis (04:35), never past it
    assert!(chip.contains("→ 04:35"), "{chip}");
    // reset, then a press and a release at one point select nothing
    reset_range_by_double_click(&mut h, y);
    let l = frame(&mut h);
    assert!(!has_range(&l));
    let p = egui::pos2(700.0, y);
    h.event(egui::Event::PointerMoved(p));
    h.run();
    h.event(ev(p, true));
    h.run();
    h.event(ev(p, false));
    let l = frame(&mut h);
    assert!(
        !has_range(&l),
        "a press and release at one point is no range"
    );
}

#[test]
fn a_click_on_a_tools_used_row_filters_the_log_by_it() {
    let mut h = session();
    let l = frame(&mut h);
    // the Bash row of the "Tools" card
    let bash = l
        .iter()
        .find(|e| e.text.as_deref() == Some("Bash") && e.y < 400.0)
        .expect("Bash row")
        .clone();
    testing::click(&mut h, egui::pos2(bash.x + 20.0, bash.y + 12.0));
    let l = frame(&mut h);
    assert!(has(&l, "tool: Bash"), "{:?}", record::all_texts(&l));
    let rows = record::all_texts(&l);
    assert!(rows.iter().any(|t| t.starts_with("Bash exit 1")));
    assert!(!rows.iter().any(|t| t.starts_with("Mình đọc")));
}

#[test]
fn the_debug_switch_shows_the_debug_rows() {
    let mut h = session();
    let l = frame(&mut h);
    assert!(!l
        .iter()
        .any(|e| e.kind == "pill" && e.text.as_deref() == Some("debug")));
    let sw = l
        .iter()
        .find(|e| e.kind == "switch")
        .expect("the switch")
        .clone();
    assert_eq!(sw.name.as_deref(), Some("off"));
    testing::click(&mut h, centre(&sw));
    let l = frame(&mut h);
    let sw = l.iter().find(|e| e.kind == "switch").unwrap();
    assert_eq!(sw.name.as_deref(), Some("on"));
    assert!(
        record::all_texts(&l)
            .iter()
            .any(|t| t.starts_with("debug ")),
        "the debug button counts them now"
    );
}

#[test]
fn a_row_opens_and_closes_with_a_click_and_keys_move_between_rows() {
    let mut h = session();
    let l = frame(&mut h);
    let row = find(
        &l,
        "Bash exit 1: cargo test -p kit-app --lib timeline:: (2 failed, 14 passed)",
    )
    .clone();
    testing::click(&mut h, egui::pos2(row.x + 40.0, row.y + 8.0));
    let l = frame(&mut h);
    assert!(has(&l, "Sao chép"), "the detail of the row is open");
    assert!(has(
        &l,
        "Bấm lại hàng để thu gọn · phím ↑ ↓ đổi hàng · Enter mở hoặc thu"
    ));
    // the arrow keys move the opened row: the next row's reason is shown instead
    assert!(
        record::all_texts(&l)
            .iter()
            .any(|t| t.contains("Bash thoát với mã 1")),
        "{:?}",
        record::all_texts(&l)
    );
    h.event(egui::Event::Key {
        key: egui::Key::ArrowDown,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    });
    let l2 = frame(&mut h);
    assert!(
        has(&l2, "Sao chép"),
        "a row is still open after the arrow key"
    );
    assert!(
        record::all_texts(&l2)
            .iter()
            .any(|t| t.contains("tool_use_error: lệnh bị chặn")),
        "{:?}",
        record::all_texts(&l2)
    );
    assert!(!record::all_texts(&l2)
        .iter()
        .any(|t| t.contains("Bash thoát với mã 1")));
    let row = find(
        &l2,
        "Bash exit 1: cargo test -p kit-app --lib timeline:: (2 failed, 14 passed)",
    )
    .clone();
    // the first row is closed now; clicking it opens it again, clicking it once more closes it
    testing::click(&mut h, egui::pos2(row.x + 40.0, row.y + 8.0));
    let l3 = frame(&mut h);
    assert!(has(&l3, "Sao chép"));
    let row = find(
        &l3,
        "Bash exit 1: cargo test -p kit-app --lib timeline:: (2 failed, 14 passed)",
    )
    .clone();
    testing::click(&mut h, egui::pos2(row.x + 40.0, row.y + 8.0));
    let l4 = frame(&mut h);
    assert!(!has(&l4, "Sao chép"));
}

/// Prints the match of every board (run with `-- --ignored --nocapture`): a work tool, not a check.
#[test]
#[ignore]
fn report_of_every_board() {
    for name in BOARDS {
        let r = design_test::report_for(name);
        println!(
            "== {name}: {}/{} = {:.1}%",
            r.matched,
            r.total,
            r.ratio() * 100.0
        );
        for u in &r.unmatched {
            println!("   {u}");
        }
    }
}
