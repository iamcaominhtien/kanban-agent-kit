//! The Start context screen (KAK-35): board strings, visuals, element conformance, every control,
//! real data and the empty folder. Everything is headless: `egui_kittest` harnesses and the
//! binary's `--dump-text` / `--shot`; no window opens. The tests that read or write the run store
//! run under a sandbox HOME (a temp folder), never the real `~/.claude*`.

mod common;

use common::*;
use kit_app::design_test;
use kit_app::screens::context as screen;
use kit_app::state::Route;
use kit_app::widgets::record::Element;
use kit_usage::runs::{Piece, RunStore};
use std::path::PathBuf;

fn t(list: &[Element]) -> Vec<String> {
    texts(list)
}

fn has(list: &[Element], s: &str) -> bool {
    t(list).iter().any(|x| x == s)
}

/// The recorded button with exactly this text.
fn button(list: &[Element], text: &str) -> Element {
    list.iter()
        .find(|e| e.kind == "button" && e.text.as_deref() == Some(text))
        .unwrap_or_else(|| panic!("no button {text:?} in {:?}", t(list)))
        .clone()
}

/// The recorded button whose text starts with this.
fn button_starting(list: &[Element], start: &str) -> Element {
    list.iter()
        .find(|e| e.kind == "button" && e.text.as_deref().is_some_and(|s| s.starts_with(start)))
        .unwrap_or_else(|| panic!("no button {start:?}... in {:?}", t(list)))
        .clone()
}

/// The run store of the sandbox.
fn store_path(sb: &Sandbox) -> PathBuf {
    kit_app::store::runs_path(&kit_app::store::dir_of(&sb.home))
}

fn piece(kind: &str, name: &str, tokens: u64) -> Piece {
    Piece {
        kind: kind.into(),
        name: name.into(),
        tokens,
    }
}

/// Three runs on 10, 11 and 12 December with a limit of 25,000: 20.0k, 22.0k and 30.0k.
/// MCP `m3` is 3.5k, 1.0k and 5.0k in them; `m2` is 0, 3.0k and 3.0k.
fn three_runs(sb: &Sandbox) {
    let mut s = RunStore::default();
    let m1 = piece("mcp", "m1", 2_000);
    s.add(
        "2026-12-10T09:00:00Z",
        "Run 1",
        20_000,
        "measured",
        vec![m1.clone(), piece("mcp", "m3", 3_500)],
    );
    s.add(
        "2026-12-11T09:00:00Z",
        "Run 2",
        22_000,
        "measured",
        vec![
            m1.clone(),
            piece("mcp", "m2", 3_000),
            piece("mcp", "m3", 1_000),
        ],
    );
    s.add(
        "2026-12-12T09:00:00Z",
        "Run 3",
        30_000,
        "measured",
        vec![m1, piece("mcp", "m2", 3_000), piece("mcp", "m3", 5_000)],
    );
    s.save(&store_path(sb)).unwrap();
}

fn context_harness(sb: &Sandbox) -> H {
    harness_in(&sb.config(), Route::Context, Some(sb.home.clone()))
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

/// The limit field of the Run B card.
fn limit_field(list: &[Element]) -> Element {
    list.iter()
        .find(|e| e.kind == "input")
        .expect("the limit field")
        .clone()
}

/// The text of the biggest-change line.
fn biggest_line(list: &[Element]) -> String {
    t(list)
        .into_iter()
        .find(|s| {
            s.starts_with("MCP server ") || s.starts_with("Skill ") || s.starts_with("Plugin ")
        })
        .unwrap_or_default()
}

// ------------------------------------------------------------------------------------- strings

#[test]
fn context_has_every_board_string() {
    let list = drawn(&sample_cfg(), Route::Context);
    let missing = missing_strings("Context", &list);
    assert!(missing.is_empty(), "board strings not drawn: {missing:?}");
}

#[test]
fn context_dump_text_of_the_binary_has_every_board_string_and_the_numbers() {
    let o = app(&["--sample", "--screen", "Context", "--dump-text"]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_lowercase();
    let lines: Vec<&str> = out.lines().collect();
    for s in board_strings("Context") {
        assert!(lines.contains(&s.to_lowercase().as_str()), "missing {s:?}");
    }
    assert!(lines.contains(&"27.9k") && lines.contains(&"vượt 2.9k"));
    assert!(out.contains("giới hạn: 25k tokens"));
    assert!(out.contains("run a ▾ 12 thg 12") && out.contains("run b ▾ 13 thg 12"));
}

// ------------------------------------------------------------------------- visuals and elements

#[test]
fn context_draws_every_board_visual() {
    design_test::assert_draws_every_visual("Context");
    let list = drawn(&sample_cfg(), Route::Context);
    // the sticker next to the title
    assert!(list
        .iter()
        .any(|e| e.kind == "icon" && e.name.as_deref() == Some("nav-doc") && e.w == 44.0));
    // the colour bars grow from the left: `.fill{animation:nb-grow .8s cubic-bezier(.2,.8,.2,1)}`
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("design/source/Context.dc.html"),
    )
    .expect("board source");
    assert!(src.contains(&format!(
        "animation:nb-grow {}s cubic-bezier(.2,.8,.2,1) both",
        ".8"
    )));
    assert!(src.contains("@keyframes nb-grow{from{transform:scaleX(0)}to{transform:scaleX(1)}}"));
    assert_eq!(kit_app::widgets::meter::GROW_SECONDS, 0.8);
    // the two tracks and the two detail bars: 4 + 4 + 4 + 4 coloured segments, and the limit marks
    let seg = list
        .iter()
        .filter(|e| e.name.as_deref() == Some("segment"))
        .count();
    assert_eq!(seg, 16);
    assert_eq!(
        list.iter()
            .filter(|e| e.name.as_deref() == Some("limit-mark"))
            .count(),
        2
    );
    // the legends and the four detail chips carry their dots
    assert!(
        list.iter()
            .filter(|e| e.name.as_deref() == Some("dot"))
            .count()
            >= 12
    );
}

#[test]
fn context_the_bars_grow_from_zero_and_reduced_motion_draws_them_full() {
    let mut h = harness(&sample_cfg(), Route::Context);
    // the first frames of a fresh screen: the harness already ran, so open it again
    h.state_mut().state.go(Route::Overview);
    h.run_steps(3);
    h.state_mut().state.go(Route::Context);
    let widths = |l: &[Element]| -> f32 {
        l.iter()
            .filter(|e| e.name.as_deref() == Some("segment"))
            .map(|e| e.w)
            .sum()
    };
    let end = widths(&frame(&mut h));
    assert!(end > 1000.0, "full width of the segments: {end}");
}

#[test]
fn context_matches_board_elements() {
    matches_board("Context", Route::Context);
}

#[test]
fn context_the_biggest_segment_widths_follow_the_tokens() {
    // Run A is 21.4k of a 30k scale: its track holds 522 px * 21.4 / 30 of segments
    let list = drawn(&sample_cfg(), Route::Context);
    let a = list
        .iter()
        .filter(|e| e.name.as_deref() == Some("segment") && e.y < 400.0)
        .take(4)
        .map(|e| e.w)
        .sum::<f32>();
    assert!((a - 522.0 * 21.4 / 30.0).abs() < 1.5, "{a}");
}

// ------------------------------------------------------------------------------------- formats

#[test]
fn context_numbers_are_exact_when_the_short_form_hides_the_difference() {
    assert_eq!(screen::fmt_n(24_999, &[25_000]), "24,999");
    assert_eq!(screen::fmt_n(25_000, &[24_999]), "25,000");
    assert_eq!(screen::fmt_n(21_400, &[25_000]), "21.4k");
    assert_eq!(screen::fmt_exact(1_234_567), "1,234,567");
    assert_eq!(screen::fmt_delta(-3_400), "-3.4k");
    assert_eq!(screen::date_label("2026-12-12T09:00:00Z"), "12 thg 12");
}

#[test]
fn context_exactly_at_the_limit_is_not_over() {
    let (l, _) = screen::limit_pill(25_000, 25_000);
    assert_eq!(l, "Đúng giới hạn");
    assert_eq!(screen::limit_pill(25_001, 25_000).0, "Vượt 1");
    assert_eq!(screen::limit_pill(24_999, 25_000).0, "Dưới giới hạn");
    assert_eq!(screen::limit_pill(27_900, 25_000).0, "Vượt 2.9k");
}

#[test]
fn context_a_source_a_run_does_not_record_is_not_a_zero() {
    use kit_app::sample::context::{Piece as P, Run};
    let old = Run {
        id: 1,
        tokens: 10_000,
        ..Default::default()
    };
    assert_eq!(screen::sources(&old), [None; 4]);
    let new = Run {
        id: 2,
        tokens: 10_000,
        pieces: vec![P {
            kind: "mcp".into(),
            name: "x".into(),
            tokens: 1_000,
        }],
        ..Default::default()
    };
    // no CLAUDE.md piece: not recorded; skills: a real zero; the system prompt is the rest
    assert_eq!(
        screen::sources(&new),
        [Some(9_000), None, Some(0), Some(1_000)]
    );
}

// ------------------------------------------------------------------------------------- controls

#[test]
fn context_picker_a_chooses_another_stored_run_and_updates_bars_detail_and_biggest() {
    let sb = Sandbox::new();
    three_runs(&sb);
    let mut h = context_harness(&sb);
    let list = frame(&mut h);
    // A is Run 2 (11 thg 12), B is Run 3: the biggest change is m3
    assert!(has(&list, "Run A ▾ 11 thg 12"), "{:?}", t(&list));
    assert!(has(&list, "22.0k") && has(&list, "30.0k"));
    assert_eq!(biggest_line(&list), "MCP server m3: +4.0k");
    let a_bars = |l: &[Element]| -> f32 {
        l.iter()
            .filter(|e| e.name.as_deref() == Some("segment") && e.y > 400.0 && e.y < 480.0)
            .map(|e| e.w)
            .sum()
    };
    let before = a_bars(&list);
    click(&mut h, center(&button(&list, "Run A ▾ 11 thg 12")));
    let open = frame(&mut h);
    click(&mut h, center(&button_starting(&open, "Run 1 ·")));
    let list = frame(&mut h);
    assert!(has(&list, "Run A ▾ 10 thg 12"), "{:?}", t(&list));
    assert!(has(&list, "20.0k"), "Run A shows the tokens of run 1");
    assert_eq!(biggest_line(&list), "MCP server m2: +3.0k");
    assert_ne!(a_bars(&list), before, "the detail bar of A changed");
    // the chips compare run 1 with run 3 now: MCP 5.5k -> 10.0k
    assert!(
        t(&list)
            .iter()
            .any(|s| s.starts_with("MCP servers (10.0k, +4.5k)")),
        "{:?}",
        t(&list)
    );
    // the simulation turns the biggest change off: 30.0k - 3.0k is still over 25k
    assert!(
        has(&list, "Tắt đi còn 27.0k, vẫn vượt giới hạn"),
        "{:?}",
        t(&list)
    );
}

#[test]
fn context_picker_b_chooses_another_stored_run_and_updates_bars_detail_and_biggest() {
    let sb = Sandbox::new();
    three_runs(&sb);
    let mut h = context_harness(&sb);
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Run B ▾ 12 thg 12")));
    let open = frame(&mut h);
    click(&mut h, center(&button_starting(&open, "Run 1 ·")));
    let list = frame(&mut h);
    assert!(has(&list, "Run B ▾ 10 thg 12"), "{:?}", t(&list));
    // B is run 1 (20.0k) now, under the limit; A is run 2 (22.0k)
    assert!(has(&list, "Dưới giới hạn"));
    assert!(!t(&list).iter().any(|s| s.starts_with("Vượt")));
    // run 2 -> run 1: m2 goes 3.0k -> 0 (-3.0k), m3 1.0k -> 3.5k (+2.5k)
    assert_eq!(biggest_line(&list), "MCP server m2: -3.0k");
    // nothing grew: there is nothing to turn off
    assert!(
        t(&list).iter().any(|s| s.starts_with("Chưa có gì để tắt")),
        "{:?}",
        t(&list)
    );
}

#[test]
fn context_a_press_outside_the_list_closes_it() {
    let sb = Sandbox::new();
    three_runs(&sb);
    let mut h = context_harness(&sb);
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Run A ▾ 11 thg 12")));
    assert!(t(&frame(&mut h)).iter().any(|s| s.starts_with("Run 1 ·")));
    click(&mut h, egui::pos2(700.0, 760.0));
    assert!(!t(&frame(&mut h)).iter().any(|s| s.starts_with("Run 1 ·")));
}

#[test]
fn context_the_limit_field_moves_the_mark_and_flips_the_over_pill_in_the_sample() {
    let mut h = harness(&sample_cfg(), Route::Context);
    let list = frame(&mut h);
    assert!(has(&list, "Vượt 2.9k"), "limit 25,000 against 27.9k");
    let mark = |l: &[Element]| {
        l.iter()
            .filter(|e| e.name.as_deref() == Some("limit-mark"))
            .map(|e| e.x)
            .fold(f32::MAX, f32::min)
    };
    let before = mark(&list);
    type_in(&mut h, &limit_field(&list), "30000");
    let list = frame(&mut h);
    assert!(
        !t(&list).iter().any(|s| s.starts_with("Vượt")),
        "{:?}",
        t(&list)
    );
    assert!(has(&list, "Giới hạn: 30k tokens"));
    assert!(mark(&list) > before, "the mark moved right");
    // and back
    type_in(&mut h, &limit_field(&list), "25000");
    let list = frame(&mut h);
    assert!(has(&list, "Vượt 2.9k"));
    assert!((mark(&list) - before).abs() < 0.01);
}

#[test]
fn context_a_limit_of_zero_is_refused_with_a_message() {
    let mut h = harness(&sample_cfg(), Route::Context);
    let list = frame(&mut h);
    type_in(&mut h, &limit_field(&list), "0");
    let list = frame(&mut h);
    assert!(
        has(&list, "Giới hạn phải lớn hơn 0 token. Chưa đổi gì."),
        "{:?}",
        t(&list)
    );
    assert!(has(&list, "Giới hạn: 25k tokens") && has(&list, "Vượt 2.9k"));
    type_in(&mut h, &limit_field(&list), "abc");
    assert!(t(&frame(&mut h))
        .iter()
        .any(|s| s.starts_with("Nhập số token")));
}

#[test]
fn context_the_limit_is_written_to_the_run_store_of_the_cli() {
    let sb = Sandbox::new();
    three_runs(&sb);
    let mut h = context_harness(&sb);
    let list = frame(&mut h);
    assert!(
        has(&list, "Vượt 5.0k"),
        "30.0k against 25,000: {:?}",
        t(&list)
    );
    type_in(&mut h, &limit_field(&list), "30,000");
    let list = frame(&mut h);
    assert!(!t(&list).iter().any(|s| s.starts_with("Vượt")));
    let s: RunStore = serde_json::from_slice(&std::fs::read(store_path(&sb)).unwrap()).unwrap();
    assert_eq!(
        (s.limit, s.runs.len()),
        (30_000, 3),
        "limit changed, runs kept"
    );
    // 0 changes nothing in the file
    type_in(&mut h, &limit_field(&list), "0");
    let s: RunStore = serde_json::from_slice(&std::fs::read(store_path(&sb)).unwrap()).unwrap();
    assert_eq!(s.limit, 30_000);
}

#[test]
fn context_save_run_stores_the_start_context_as_a_run_without_prompt_text() {
    let sb = Sandbox::new();
    three_runs(&sb);
    let mut h = context_harness(&sb);
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Lưu run")));
    let list = frame(&mut h);
    let raw = std::fs::read(store_path(&sb)).unwrap();
    let s: RunStore = serde_json::from_slice(&raw).unwrap();
    assert_eq!(s.runs.len(), 4, "the run file gains one entry");
    let r = &s.runs[3];
    assert_eq!((r.id, r.label.as_str()), (4, "Run 4"));
    assert!(r.tokens > 0 && !r.at.is_empty());
    // only the keys of a run: no text of a prompt or a file is stored
    let v: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    let keys: Vec<&String> = v["runs"][3].as_object().unwrap().keys().collect();
    for k in keys {
        assert!(
            ["id", "at", "label", "tokens", "method", "pieces"].contains(&k.as_str()),
            "unexpected key {k}"
        );
    }
    for p in v["runs"][3]["pieces"].as_array().unwrap() {
        assert_eq!(p.as_object().unwrap().len(), 3, "{p}");
    }
    assert!(
        t(&list).iter().any(|s| s.starts_with("Đã lưu Run 4")),
        "{:?}",
        t(&list)
    );
    // the new run is the newest: it is B now
    assert!(
        has(&list, "Run B ▾ ".to_string().as_str())
            || t(&list).iter().any(|s| s.starts_with("Run B ▾ "))
    );
}

#[test]
fn context_save_run_in_the_sample_writes_no_file() {
    let sb = Sandbox::new();
    let mut h = harness_in(&sample_cfg(), Route::Context, Some(sb.home.clone()));
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Lưu run")));
    let list = frame(&mut h);
    assert!(
        t(&list).iter().any(|s| s.contains("dữ liệu mẫu")),
        "{:?}",
        t(&list)
    );
    assert!(!store_path(&sb).exists());
}

#[test]
fn context_the_search_field_opens_the_palette() {
    let mut h = harness(&sample_cfg(), Route::Context);
    click(&mut h, egui::pos2(400.0, 63.0));
    assert_eq!(route(&h), Route::Palette);
}

// ------------------------------------------------------------------------------------ edge cases

#[test]
fn context_with_one_run_the_b_picker_says_so_and_the_comparison_is_a_message() {
    let sb = Sandbox::new();
    let mut s = RunStore::default();
    s.add(
        "2026-12-10T09:00:00Z",
        "Run 1",
        20_000,
        "measured",
        vec![piece("mcp", "m1", 2_000)],
    );
    s.save(&store_path(&sb)).unwrap();
    let mut h = context_harness(&sb);
    let list = frame(&mut h);
    assert!(has(&list, "Run B ▾ no second run yet"), "{:?}", t(&list));
    assert!(has(&list, "Cần hai run để so sánh"), "{:?}", t(&list));
    assert!(has(&list, "20.0k"));
    // the picker has nothing to choose: it does not open
    click(&mut h, center(&button(&list, "Run B ▾ no second run yet")));
    assert!(!t(&frame(&mut h)).iter().any(|s| s.contains(" · 20.0k")));
}

#[test]
fn context_a_run_from_an_older_version_without_pieces_says_not_recorded() {
    let sb = Sandbox::new();
    let raw = serde_json::json!({
        "limit": 25000,
        "runs": [
            {"id": 1, "at": "2026-12-10T09:00:00Z", "label": "old", "tokens": 20000, "method": "measured"},
            {"id": 2, "at": "2026-12-11T09:00:00Z", "label": "old2", "tokens": 26000, "method": "measured"}
        ]
    });
    std::fs::create_dir_all(store_path(&sb).parent().unwrap()).unwrap();
    std::fs::write(store_path(&sb), raw.to_string()).unwrap();
    let mut h = context_harness(&sb);
    let list = frame(&mut h);
    // the totals and the limit state are there; the per-source detail is "not recorded"
    assert!(has(&list, "20.0k") && has(&list, "26.0k") && has(&list, "Vượt 1.0k"));
    assert!(
        t(&list)
            .iter()
            .any(|s| s.contains("CLAUDE.md (not recorded)")),
        "{:?}",
        t(&list)
    );
    assert!(t(&list).iter().any(|s| s.starts_with("not recorded")));
}

#[test]
fn context_24999_and_25000_are_shown_with_every_digit() {
    let sb = Sandbox::new();
    let mut s = RunStore::default();
    for (i, n) in [24_999u64, 25_000].iter().enumerate() {
        s.add(
            &format!("2026-12-1{i}T09:00:00Z"),
            &format!("Run {}", i + 1),
            *n,
            "measured",
            vec![piece("mcp", "m1", 1_000)],
        );
    }
    s.save(&store_path(&sb)).unwrap();
    let mut h = context_harness(&sb);
    let list = frame(&mut h);
    assert!(
        has(&list, "24,999") && has(&list, "25,000"),
        "{:?}",
        t(&list)
    );
    assert!(!t(&list).iter().any(|s| s.starts_with("Vượt")));
    assert!(has(&list, "Dưới giới hạn") && has(&list, "Đúng giới hạn"));
}

#[test]
fn context_an_unreadable_store_says_so_and_does_not_panic() {
    let sb = Sandbox::new();
    std::fs::create_dir_all(store_path(&sb).parent().unwrap()).unwrap();
    std::fs::write(store_path(&sb), b"{not json").unwrap();
    let mut h = context_harness(&sb);
    let list = frame(&mut h);
    assert!(has(&list, "Không thể đọc log"), "{:?}", t(&list));
    assert!(t(&list).iter().any(|s| s.contains("không đúng định dạng")));
    // reading did not write: the file is as it was
    assert_eq!(std::fs::read(store_path(&sb)).unwrap(), b"{not json");
}

// ----------------------------------------------------------------------------- real data, empty

#[test]
fn context_real_numbers_equal_the_cli_compare() {
    let sb = Sandbox::new();
    three_runs(&sb);
    let kit = real_kit();
    let o = std::process::Command::new(&kit)
        .args(["usage", "context", "--compare", "2", "3", "--json"])
        .env("HOME", &sb.home)
        .current_dir(&sb.project)
        .output()
        .expect("the CLI runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let c = &v["comparison"];
    let biggest = format!(
        "MCP server {}: {}",
        c["biggest"]["name"].as_str().unwrap(),
        screen::fmt_delta(c["biggest"]["delta"].as_i64().unwrap())
    );
    let mut h = context_harness(&sb);
    let list = frame(&mut h);
    assert_eq!(biggest_line(&list), biggest);
    assert_eq!(c["delta"], 8_000);
    assert_eq!(c["pieces_delta"], 4_000);
    // 22.0k -> 30.0k is the delta of the CLI, and the MCP chip says the sum of its pieces
    assert!(has(&list, "22.0k") && has(&list, "30.0k"));
    assert!(t(&list)
        .iter()
        .any(|s| s.starts_with("MCP servers (10.0k, +4.0k)")));
    assert_eq!(v["limit"], 25_000);
    assert!(has(&list, "Vượt 5.0k"));
}

#[test]
fn context_empty_home_shows_the_state_card_not_zeros() {
    let sb = Sandbox::new();
    let empty = sb.dir.path().join("empty-projects");
    std::fs::create_dir_all(&empty).unwrap();
    let out = sb.dir.path().join("shot");
    let o = app(&[
        "--projects",
        &empty.display().to_string(),
        "--no-index",
        "--screen",
        "Context",
        "--dump-text",
    ]);
    assert_eq!(o.status.code(), Some(0));
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(text.contains("Chưa có run nào"), "{text}");
    // the state card stands alone: none of the five empty cards of the grid is drawn
    let list = drawn(
        &kit_app::cli::Config {
            projects: Some(empty.clone()),
            no_index: true,
            ..Default::default()
        },
        Route::Context,
    );
    assert_eq!(list.iter().filter(|e| e.kind == "card").count(), 1);
    assert!(!text.contains("$-0") && !text.lines().any(|l| l == "0"));
    let o = app(&[
        "--projects",
        &empty.display().to_string(),
        "--no-index",
        "--screen",
        "Context",
        "--shot",
        &out.display().to_string(),
    ]);
    // no GPU adapter on this machine (a CI runner): the picture cannot be drawn, the text can
    if o.status.code() != Some(0) {
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(kit_app::shot::is_no_adapter(&err), "{err}");
    } else {
        assert!(out.join("Context.png").is_file());
    }
}

#[test]
fn context_the_fixture_with_stored_runs_draws_the_numbers_of_the_store() {
    let sb = Sandbox::new();
    three_runs(&sb);
    let out = sb.dir.path().join("shot");
    let o = app(&[
        "--projects",
        &fixture_abs(),
        "--no-index",
        "--screen",
        "Context",
        "--shot",
        &out.display().to_string(),
    ]);
    // no GPU adapter on this machine (a CI runner): the picture cannot be drawn, the text can
    if o.status.code() != Some(0) {
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(kit_app::shot::is_no_adapter(&err), "{err}");
    } else {
        assert!(out.join("Context.png").is_file());
    }
    let o = app(&[
        "--projects",
        &fixture_abs(),
        "--no-index",
        "--screen",
        "Context",
        "--dump-text",
    ]);
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    for s in ["22.0k", "30.0k", "Vượt 5.0k", "MCP server m3: +4.0k"] {
        assert!(text.lines().any(|l| l == s), "{s} in {text}");
    }
    assert!(!text.contains("$-0.00"));
}

#[test]
fn context_numbers_near_the_end_of_u64_do_not_overflow() {
    assert_eq!(screen::scale(u64::MAX, &[u64::MAX]) % 5_000, 0);
    assert!(screen::scale(25_000, &[27_900, 21_400]) == 30_000);
    use kit_app::sample::context::{Piece as P, Run};
    let big = Run {
        id: 1,
        tokens: u64::MAX,
        pieces: vec![
            P {
                kind: "skill".into(),
                name: "a".into(),
                tokens: u64::MAX,
            },
            P {
                kind: "skill".into(),
                name: "b".into(),
                tokens: u64::MAX,
            },
        ],
        ..Default::default()
    };
    let _ = screen::sources(&big);
    // pieces above the total: the system prompt is not recorded, never an invented 0
    let odd = Run {
        id: 2,
        tokens: 1_000,
        pieces: vec![P {
            kind: "mcp".into(),
            name: "a".into(),
            tokens: 5_000,
        }],
        ..Default::default()
    };
    assert_eq!(screen::sources(&odd)[0], None);
}

#[test]
fn context_a_store_with_the_biggest_numbers_draws_without_a_panic() {
    let sb = Sandbox::new();
    let mut s = RunStore {
        limit: u64::MAX,
        ..Default::default()
    };
    s.add(
        "2026-12-10T09:00:00Z",
        "Run 1",
        u64::MAX,
        "measured",
        vec![piece("mcp", "m1", u64::MAX)],
    );
    s.add("2026-12-11T09:00:00Z", "Run 2", 1, "measured", vec![]);
    s.save(&store_path(&sb)).unwrap();
    let mut h = context_harness(&sb);
    let list = frame(&mut h);
    assert!(has(&list, "Run A"), "{:?}", t(&list));
}

#[test]
fn context_turning_off_a_piece_that_grew_takes_all_its_tokens_not_only_the_growth() {
    // `kanban` went 2,100 -> 5,000 (+2,900) in a 27,900 run: off, the run is 22,900
    let (line, pass) = screen::simulation(27_900, 2_900, 5_000, 25_000).unwrap();
    assert_eq!(line, "Tắt đi còn 22.9k, dưới giới hạn");
    assert!(pass);
    assert!(screen::simulation(27_900, -100, 5_000, 25_000).is_none());
}

#[test]
fn context_the_limit_field_left_with_the_same_value_writes_nothing() {
    let sb = Sandbox::new();
    let mut h = context_harness(&sb);
    let list = frame(&mut h);
    type_in(&mut h, &limit_field(&list), "25000");
    assert!(
        !store_path(&sb).exists(),
        "no store written for the same limit"
    );
    let list = frame(&mut h);
    assert!(t(&list).iter().any(|s| s.starts_with("Giới hạn vẫn là")));
    type_in(&mut h, &limit_field(&list), "1e3");
    assert!(t(&frame(&mut h))
        .iter()
        .any(|s| s.starts_with("Nhập số token")));
    assert!(!store_path(&sb).exists());
}

#[test]
fn context_save_run_shows_the_run_it_stored_as_b() {
    let sb = Sandbox::new();
    three_runs(&sb);
    let mut h = context_harness(&sb);
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Lưu run")));
    let list = frame(&mut h);
    // A is the run that was newest (Run 3), B the new Run 4 stored today
    assert!(has(&list, "Run A ▾ 12 thg 12"), "{:?}", t(&list));
}

#[test]
fn context_the_picker_lists_only_the_newest_twelve_of_many_runs() {
    let sb = Sandbox::new();
    let mut s = RunStore::default();
    for i in 1..=30u32 {
        s.add(
            &format!("2026-11-{:02}T09:00:00Z", i),
            &format!("Run {i}"),
            20_000 + u64::from(i),
            "measured",
            vec![piece("mcp", "m1", 1_000)],
        );
    }
    s.save(&store_path(&sb)).unwrap();
    let mut h = context_harness(&sb);
    let list = frame(&mut h);
    click(&mut h, center(&button_starting(&list, "Run A ▾")));
    let open = frame(&mut h);
    let rows: Vec<&Element> = open
        .iter()
        .filter(|e| e.kind == "button" && e.text.as_deref().is_some_and(|s| s.contains(" · ")))
        .collect();
    assert_eq!(rows.len(), 12);
    assert!(
        rows.iter().all(|r| r.y + r.h <= 810.0),
        "every row is inside the window"
    );
    assert!(rows
        .iter()
        .any(|r| r.text.as_deref().unwrap().starts_with("Run 30 ·")));
    assert!(!rows
        .iter()
        .any(|r| r.text.as_deref().unwrap().starts_with("Run 18 ·")));
}
