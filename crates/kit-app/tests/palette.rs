//! The command palette (KAK-39): board strings, visuals, element conformance, typing to filter,
//! the keys, every row, the two actions, the search field of every screen and the `G` chords.
//! Everything is headless (`egui_kittest`, `--dump-text`, `--shot`); no window opens.

mod common;

use common::*;
use egui::{Key, Modifiers};
use kit_app::design_test;
use kit_app::screens::palette as screen;
use kit_app::state::Route;
use kit_app::widgets::record::{self, Element};

fn t(list: &[Element]) -> Vec<String> {
    texts(list)
}

/// The rows of the palette in the latest frame, top to bottom (the modal's `button`s).
fn rows(list: &[Element]) -> Vec<Element> {
    let mut v: Vec<Element> = list
        .iter()
        .filter(|e| e.kind == "button" && e.x == 426.0)
        .cloned()
        .collect();
    v.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap());
    v
}

fn row_labels(list: &[Element]) -> Vec<String> {
    rows(list).into_iter().filter_map(|e| e.name).collect()
}

/// The app on `route` with the sample data, the palette opened with Cmd+K.
fn opened_from(route: Route) -> H {
    let mut h = harness(&sample_cfg(), route);
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.run_steps(3);
    assert_eq!(self::route(&h), Route::Palette);
    h
}

fn type_text(h: &mut H, s: &str) {
    h.event(egui::Event::Text(s.to_string()));
    h.run_steps(3);
}

fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_steps(3);
}

// ------------------------------------------------------------------- strings, visuals, elements

#[test]
fn palette_has_every_board_string() {
    let list = drawn(&sample_cfg(), Route::Palette);
    let missing = missing_strings("Palette", &list);
    assert!(missing.is_empty(), "board strings not drawn: {missing:?}");
}

#[test]
fn palette_dump_text_of_the_binary_has_every_board_string() {
    let o = app(&["--sample", "--screen", "Palette", "--dump-text"]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_lowercase();
    let lines: Vec<&str> = out.lines().collect();
    for s in board_strings("Palette") {
        assert!(lines.contains(&s.to_lowercase().as_str()), "missing {s:?}");
    }
}

#[test]
fn palette_draws_every_board_visual() {
    design_test::assert_draws_every_visual("Palette");
    let list = drawn(&sample_cfg(), Route::Palette);
    // the Overview under the scrim has its 6 cards, and the modal is the 7th
    assert_eq!(record::cards(&list).len(), 7);
    assert_eq!(rows(&list).len(), 12);
    // the board's bars grow (nb-up) and its ring draws (nb-ringdraw), with their durations
    assert_eq!(kit_app::widgets::anim::of("bar").unwrap().seconds, 0.7);
    assert_eq!(kit_app::widgets::anim::of("ringarc").unwrap().delay, 1.1);
}

#[test]
fn palette_matches_board_elements() {
    matches_board("Palette", Route::Palette);
}

// ------------------------------------------------------------------------------------ controls

#[test]
fn palette_typing_filters_the_rows() {
    let mut h = opened_from(Route::Usage);
    assert_eq!(row_labels(&frame(&mut h)).len(), 12);
    type_text(&mut h, "ses");
    let labels = row_labels(&frame(&mut h));
    assert_eq!(
        labels,
        vec!["Lịch sử phiên".to_string(), "Phiên gần nhất".to_string()],
        "only Sessions and Session remain"
    );
    // Vietnamese letters can be typed without their marks
    let mut h = opened_from(Route::Usage);
    type_text(&mut h, "du an");
    assert_eq!(row_labels(&frame(&mut h)), vec!["Dự án".to_string()]);
}

#[test]
fn palette_enter_opens_the_first_row() {
    let mut h = opened_from(Route::Usage);
    type_text(&mut h, "ses");
    press(&mut h, Key::Enter);
    assert_eq!(route(&h), Route::Sessions);
    // with nothing typed, the first row is the Overview
    let mut h = opened_from(Route::Usage);
    press(&mut h, Key::Enter);
    assert_eq!(route(&h), Route::Overview);
}

#[test]
fn palette_escape_closes_it_and_shows_the_screen_before() {
    let mut h = opened_from(Route::Usage);
    press(&mut h, Key::Escape);
    assert_eq!(route(&h), Route::Usage);
    // opened as the first screen (--screen Palette), it closes onto the Overview
    let mut h = harness(&sample_cfg(), Route::Palette);
    press(&mut h, Key::Escape);
    assert_eq!(route(&h), Route::Overview);
}

#[test]
fn palette_arrow_keys_move_the_selection() {
    let mut h = opened_from(Route::Usage);
    assert_eq!(screen::selected(&h.ctx), 0);
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::ArrowDown);
    assert_eq!(screen::selected(&h.ctx), 2);
    press(&mut h, Key::ArrowUp);
    assert_eq!(screen::selected(&h.ctx), 1);
    // the selected row is the lit one
    let list = frame(&mut h);
    let lit: Vec<_> = rows(&list)
        .into_iter()
        .filter(|e| e.fill == Some([255, 216, 107]))
        .filter_map(|e| e.name)
        .collect();
    assert_eq!(lit, vec!["Dự án".to_string()]);
    press(&mut h, Key::Enter);
    assert_eq!(route(&h), Route::Projects);
    // up from the first row goes to the last one, and down from the last to the first
    let mut h = opened_from(Route::Usage);
    press(&mut h, Key::ArrowUp);
    assert_eq!(screen::selected(&h.ctx), 11);
    press(&mut h, Key::ArrowDown);
    assert_eq!(screen::selected(&h.ctx), 0);
}

#[test]
fn palette_each_row_opens_its_screen() {
    let want = [
        Route::Overview,
        Route::Projects,
        Route::Sessions,
        Route::Usage,
        Route::Loaded,
        Route::Context,
        Route::Insights,
        Route::Live,
        Route::Settings,
        Route::States,
        Route::Turnoff,
        Route::AiRun,
    ];
    for (i, route_after) in want.into_iter().enumerate() {
        // from Session, so that no row is the screen already shown
        let mut h = opened_from(Route::Session);
        let list = frame(&mut h);
        let r = rows(&list);
        click(&mut h, center(&r[i]));
        assert_eq!(route(&h), route_after, "row {i} {:?}", r[i].name);
    }
}

#[test]
fn palette_the_two_actions_run_what_their_buttons_run() {
    // Turn off: the dialog of the Turn off buttons, over Loaded
    let mut h = opened_from(Route::Usage);
    type_text(&mut h, "turn off");
    press(&mut h, Key::Enter);
    assert_eq!(route(&h), Route::Turnoff);
    let t1 = t(&frame(&mut h));
    assert!(t1.iter().any(|s| s == "Đã tải, chưa dùng"), "{t1:?}");
    // AI run: the dialog of the AI estimate badges, over Insights
    let mut h = opened_from(Route::Usage);
    type_text(&mut h, "ai run");
    press(&mut h, Key::Enter);
    assert_eq!(route(&h), Route::AiRun);
    let t2 = t(&frame(&mut h));
    assert!(t2.iter().any(|s| s == "Insights"), "{t2:?}");
}

#[test]
fn palette_no_match_shows_a_row_and_enter_does_nothing() {
    let mut h = opened_from(Route::Usage);
    type_text(&mut h, "zzzz");
    let list = frame(&mut h);
    assert!(rows(&list).is_empty());
    assert!(t(&list).contains(&"Không có mục nào khớp".to_string()));
    press(&mut h, Key::Enter);
    assert_eq!(route(&h), Route::Palette);
    // an arrow key with no row does not panic
    press(&mut h, Key::ArrowDown);
    assert_eq!(route(&h), Route::Palette);
}

#[test]
fn palette_a_click_on_the_scrim_closes_it() {
    let mut h = opened_from(Route::Usage);
    click(&mut h, egui::pos2(100.0, 400.0));
    assert_eq!(route(&h), Route::Usage);
}

#[test]
fn palette_the_search_field_of_each_of_the_14_screens_opens_it() {
    for r in Route::ALL {
        let mut h = harness(&sample_cfg(), r);
        click(&mut h, egui::pos2(400.0, 63.0));
        if route(&h) != Route::Palette {
            // an overlay (the palette itself, Turn off, AI run) has a scrim over the search
            // field: a click closes the palette and the Turn off dialog, so the next one opens the
            // palette; the AI run dialog is closed by its own buttons, and Cmd+K opens the palette
            assert!(
                matches!(r, Route::Palette | Route::Turnoff | Route::AiRun),
                "{}",
                r.name()
            );
            click(&mut h, egui::pos2(400.0, 63.0));
            if route(&h) != Route::Palette {
                assert_eq!(r, Route::AiRun);
                h.key_press_modifiers(Modifiers::COMMAND, Key::K);
                h.run_steps(3);
            }
        }
        assert_eq!(route(&h), Route::Palette, "from {}", r.name());
        // and the palette shows the 12 rows with nothing typed
        assert_eq!(row_labels(&frame(&mut h)).len(), 12, "from {}", r.name());
    }
}

#[test]
fn palette_command_k_opens_it_from_each_of_the_14_screens() {
    for r in Route::ALL {
        let mut h = harness(&sample_cfg(), r);
        h.key_press_modifiers(Modifiers::COMMAND, Key::K);
        h.run_steps(3);
        assert_eq!(route(&h), Route::Palette, "from {}", r.name());
    }
}

#[test]
fn palette_g_then_a_letter_goes_to_the_screens_of_the_spec() {
    let want = [
        (Key::O, Route::Overview),
        (Key::P, Route::Projects),
        (Key::S, Route::Sessions),
        (Key::U, Route::Usage),
        (Key::L, Route::Loaded),
        (Key::C, Route::Context),
        (Key::I, Route::Insights),
        (Key::V, Route::Live),
        (Key::Comma, Route::Settings),
    ];
    assert_eq!(screen::CHORDS.len(), want.len());
    for (key, to) in want {
        // from a screen that is none of them
        let mut h = harness(&sample_cfg(), Route::States);
        press(&mut h, Key::G);
        press(&mut h, key);
        assert_eq!(route(&h), to, "G then {key:?}");
    }
}

#[test]
fn palette_typing_g_then_a_letter_in_the_search_field_is_text_not_a_chord() {
    let mut h = opened_from(Route::Usage);
    press(&mut h, Key::G);
    type_text(&mut h, "g");
    press(&mut h, Key::O);
    assert_eq!(route(&h), Route::Palette);
}

#[test]
fn palette_each_chord_shown_in_a_row_is_the_chord_that_works() {
    // the chip of a row and CHORDS agree
    for row in screen::ROWS.iter() {
        if let (Some(chord), screen::Target::Screen(r)) = (row.chord, row.target) {
            let key = chord.split(' ').nth(1).unwrap();
            let k = if key == "," {
                Key::Comma
            } else {
                Key::from_name(key).unwrap()
            };
            assert_eq!(screen::chord_target(k), Some(r), "{chord}");
        }
    }
}

// ----------------------------------------------------------------------- real data (criteria 4, 5)

#[test]
fn palette_binary_on_the_fixture_and_on_an_empty_folder_exits_0() {
    let empty = tempfile::tempdir().unwrap();
    for (p, want_empty) in [
        (fixture_abs(), false),
        (empty.path().display().to_string(), true),
    ] {
        let o = app(&[
            "--projects",
            &p,
            "--no-index",
            "--screen",
            "Palette",
            "--dump-text",
        ]);
        assert_eq!(o.status.code(), Some(0));
        let out = String::from_utf8_lossy(&o.stdout).to_string();
        assert!(out.lines().any(|l| l == "Các trạng thái"), "{out}");
        assert!(!out.contains("$-0.00") && !out.contains("Err(") && !out.contains("panicked"));
        assert!(!out.contains("Sample data"));
        assert_eq!(out.lines().any(|l| l == "Dự án trống"), want_empty, "{out}");
    }
}

#[test]
fn palette_shot_on_the_fixture_writes_a_picture() {
    let shots = tempfile::tempdir().unwrap();
    let o = app(&[
        "--projects",
        &fixture_abs(),
        "--no-index",
        "--screen",
        "Palette",
        "--shot",
        shots.path().to_str().unwrap(),
    ]);
    let err = String::from_utf8_lossy(&o.stderr).to_lowercase();
    if o.status.code() != Some(0) && err.contains("adapter") {
        return; // no GPU on this machine: the picture is checked where there is one
    }
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(shots.path().join("Palette.png").is_file());
}

#[test]
fn palette_filter_is_case_and_mark_insensitive() {
    assert_eq!(screen::fold("Dự Án Đã"), "du an da");
    assert_eq!(screen::filter("SES").len(), 2);
    assert_eq!(screen::filter("").len(), 12);
    assert!(screen::filter("zzz").is_empty());
}

#[test]
fn palette_g_chords_still_work_after_tab_moved_the_focus() {
    let mut h = harness(&sample_cfg(), Route::States);
    press(&mut h, Key::Tab);
    press(&mut h, Key::G);
    press(&mut h, Key::O);
    assert_eq!(route(&h), Route::Overview);
}

#[test]
fn palette_another_key_between_g_and_the_letter_ends_the_chord() {
    let mut h = harness(&sample_cfg(), Route::States);
    press(&mut h, Key::G);
    press(&mut h, Key::X);
    press(&mut h, Key::O);
    assert_eq!(route(&h), Route::States);
}

#[test]
fn palette_escape_over_the_turn_off_dialog_closes_only_the_palette() {
    let mut h = harness(&sample_cfg(), Route::Turnoff);
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.run_steps(3);
    assert_eq!(route(&h), Route::Palette);
    press(&mut h, Key::Escape);
    assert_eq!(route(&h), Route::Turnoff);
}
