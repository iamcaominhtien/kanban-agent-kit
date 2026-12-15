//! The loaded-vs-used screen (KAK-34): board strings, visuals, element conformance, every control,
//! real data and the empty folder. Everything is headless: `egui_kittest` harnesses and the
//! binary's `--dump-text` / `--shot`; no window opens.

mod common;

use common::*;
use kit_app::design_test;
use kit_app::sample::{self, loaded::Data};
use kit_app::screens::loaded as screen;
use kit_app::state::Route;
use kit_app::widgets::record::Element;

fn pill_labels(list: &[Element]) -> Vec<String> {
    // the kind pills of the rows, top to bottom
    let mut v: Vec<&Element> = list
        .iter()
        .filter(|e| e.kind == "pill" && e.w == 74.0)
        .collect();
    v.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap());
    v.iter().filter_map(|e| e.text.clone()).collect()
}

// ------------------------------------------------------------------------------------- strings

#[test]
fn loaded_has_every_board_string() {
    let list = drawn(&sample_cfg(), Route::Loaded);
    let missing = missing_strings("Loaded", &list);
    assert!(missing.is_empty(), "board strings not drawn: {missing:?}");
}

#[test]
fn loaded_dump_text_of_the_binary_has_every_board_string_and_the_totals() {
    let o = app(&["--sample", "--screen", "Loaded", "--dump-text"]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_lowercase();
    let lines: Vec<&str> = out.lines().collect();
    for s in board_strings("Loaded") {
        assert!(lines.contains(&s.to_lowercase().as_str()), "missing {s:?}");
    }
    assert!(lines.contains(&"37") && lines.contains(&"6.9k tokens") && out.contains("turn off"));
}

// ------------------------------------------------------------------------- visuals and elements

#[test]
fn loaded_draws_every_board_visual() {
    design_test::assert_draws_every_visual("Loaded");
    // the bulb sticker next to the title, and the rows' buttons and pills
    let list = drawn(&sample_cfg(), Route::Loaded);
    assert!(list
        .iter()
        .any(|e| e.kind == "icon" && e.name.as_deref() == Some("bulb") && e.w == 44.0));
    // the one animation of this board that the screen draws: the rays of the bulb (`nb-rays`)
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("design/source/Loaded.dc.html"),
    )
    .expect("board source");
    let rule = src
        .lines()
        .find(|l| l.contains(".nb-rays{animation:nb-blink "))
        .expect("the rays rule");
    assert!(rule.contains(&format!(
        "nb-blink {}s steps(2,jump-none) infinite",
        screen::RAYS_BLINK_SECONDS
    )));
    assert!(src.contains("@keyframes nb-blink{0%{opacity:1}50%{opacity:.3}100%{opacity:1}}"));
    assert_eq!(screen::RAYS_LOW_OPACITY, 0.3);
    // full for the first quarter, dim for the middle half, full for the last quarter
    assert_eq!(screen::rays_opacity(0.0), 1.0);
    assert_eq!(screen::rays_opacity(0.4), 0.3);
    assert_eq!(screen::rays_opacity(1.0), 0.3);
    assert_eq!(screen::rays_opacity(1.2), 1.0);
    assert_eq!(screen::rays_opacity(1.4 + 0.1), 1.0);
}

#[test]
fn loaded_a_turn_off_button_lifts_on_hover_as_the_board_says() {
    // no GPU adapter on this machine (a CI runner): the builder panics, the pixel check cannot run
    if let Err(p) = std::panic::catch_unwind(hover_check) {
        // only a missing adapter may skip the check; any other failure is a failure
        if !kit_app::shot::is_no_adapter(&kit_app::shot::panic_text(p.as_ref())) {
            std::panic::resume_unwind(p);
        }
    }
}

fn hover_check() {
    // `.nb:hover` moves the button by translate(-1px,-1px): its ink edge moves one pixel left
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 810.0))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .allow_missing_glyphs()
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(300)
        .with_context_setup(kit_app::shot::setup)
        .wgpu()
        .build_ui_state(
            |ui, app: &mut kit_app::app::App| {
                kit_app::widgets::record::restart();
                app.draw(ui);
            },
            kit_app::app::App::new(&sample_cfg(), Route::Loaded),
        );
    h.run_steps(5);
    let b = turn_off_buttons(&frame_of(&mut h))[0].clone();
    let probe = (b.x as u32 - 1, (b.y + 17.0) as u32);
    let at = |img: &image::RgbaImage| img.get_pixel(probe.0, probe.1).0[..3].to_vec();
    let rest = match h.render() {
        Ok(img) => at(&img),
        // no GPU adapter on this machine (a CI runner): the pixel check cannot run here
        Err(_) => return,
    };
    assert_eq!(
        rest,
        vec![255, 243, 204],
        "at rest the pixel left of the button is the row"
    );
    h.event(egui::Event::PointerMoved(center(&b)));
    h.run_steps(30);
    let hover = at(&h.render().expect("render"));
    assert_eq!(
        hover,
        vec![28, 25, 23],
        "on hover the ink edge moved one pixel left"
    );
}

fn frame_of(h: &mut egui_kittest::Harness<'static, kit_app::app::App>) -> Vec<Element> {
    kit_app::widgets::record::begin();
    h.run_steps(2);
    let l = kit_app::widgets::record::take();
    kit_app::widgets::record::begin();
    l
}

#[test]
fn loaded_matches_board_elements() {
    matches_board("Loaded", Route::Loaded);
}

// ------------------------------------------------------------------------------------- controls

fn tab_click(h: &mut H, label: &str) -> Vec<Element> {
    let list = frame(h);
    let tab = list
        .iter()
        .find(|e| e.kind == "button" && e.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("no tab {label}"))
        .clone();
    click(h, center(&tab));
    frame(h)
}

#[test]
fn loaded_tab_unused_is_the_default_with_nine_rows() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    let list = frame(&mut h);
    let kinds = pill_labels(&list);
    assert_eq!(kinds.len(), 9);
    assert_eq!(kinds[0], "MCP");
    let t = texts(&list);
    assert!(t.contains(&"Chưa dùng (9)".to_string()));
}

#[test]
fn loaded_tab_all_shows_the_37_rows_and_scrolls_to_the_last() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    let list = tab_click(&mut h, "Tất cả (37)");
    let kinds = pill_labels(&list);
    assert_eq!(kinds[0], "MCP", "the first row is computer-use");
    assert!(texts(&list).contains(&"computer-use".to_string()));
    // 9 rows fit; a scroll of the wheel reaches the end of the 37
    h.event(egui::Event::PointerMoved(egui::pos2(700.0, 500.0)));
    h.run_steps(2);
    for _ in 0..40 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -300.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Default::default(),
        });
        h.run_steps(2);
    }
    let end = frame(&mut h);
    let t = texts(&end);
    assert!(t.contains(&"Grep".to_string()), "the last row: {t:?}");
    assert!(!t.contains(&"computer-use".to_string()));
    // the used rows say they are in use and carry a Turn off button too
    assert!(t.contains(&"Đang dùng".to_string()));
}

#[test]
fn loaded_tab_skills_shows_only_skills() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    let list = tab_click(&mut h, "Skills");
    let kinds = pill_labels(&list);
    assert!(
        !kinds.is_empty() && kinds.iter().all(|k| k == "Skill"),
        "{kinds:?}"
    );
    let want = sample::build()
        .loaded
        .rows
        .iter()
        .filter(|r| r.kind == "skill")
        .count();
    assert_eq!(
        want,
        screen::rows_of(&sample::build().loaded, screen::TAB_SKILLS).len()
    );
}

#[test]
fn loaded_tab_mcp_servers_shows_only_mcp_servers() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    let list = tab_click(&mut h, "MCP servers");
    let kinds = pill_labels(&list);
    let want = screen::rows_of(&sample::build().loaded, screen::TAB_MCP).len();
    assert_eq!(kinds.len(), want);
    assert_eq!(want, 5);
    assert!(kinds.iter().all(|k| k == "MCP"));
    assert_eq!(
        texts(&list).iter().filter(|s| *s == "computer-use").count(),
        1
    );
}

#[test]
fn loaded_tab_plugins_shows_only_plugins() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    let list = tab_click(&mut h, "Plugins");
    let kinds = pill_labels(&list);
    assert_eq!(
        kinds.len(),
        screen::rows_of(&sample::build().loaded, screen::TAB_PLUGINS).len()
    );
    assert_eq!(kinds.len(), 5);
    assert!(kinds.iter().all(|k| k == "Plugin"));
}

#[test]
fn loaded_a_tab_with_no_rows_says_so() {
    let mut cfg = sample_cfg();
    cfg.sample = true;
    let mut h = harness(&cfg, Route::Loaded);
    h.state_mut()
        .state
        .data
        .sample
        .as_mut()
        .unwrap()
        .loaded
        .rows
        .retain(|r| r.kind != "plugin");
    let list = tab_click(&mut h, "Plugins");
    assert!(texts(&list).contains(&"Không có mục nào ở tab này.".to_string()));
}

#[test]
fn loaded_clicking_the_third_turn_off_opens_the_dialog_for_that_row() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    let list = frame(&mut h);
    let buttons = turn_off_buttons(&list);
    assert_eq!(buttons.len(), 9);
    click(&mut h, center(&buttons[2]));
    assert_eq!(route(&h), Route::Turnoff);
    let t = texts(&frame(&mut h));
    assert!(t.contains(&"Tắt jira-sync-beta?".to_string()), "{t:?}");
}

#[test]
fn loaded_every_one_of_the_nine_turn_off_buttons_opens_its_own_dialog() {
    let names = [
        "computer-use",
        "legacy-deploy-v1",
        "jira-sync-beta",
        "old-changelog",
        "tmp-notes",
        "demo-recipe",
        "stale-checklist",
        "scratch-pad",
        "old-readme-gen",
    ];
    for (i, n) in names.iter().enumerate() {
        let mut h = harness(&sample_cfg(), Route::Loaded);
        let buttons = turn_off_buttons(&frame(&mut h));
        click(&mut h, center(&buttons[i]));
        let t = texts(&frame(&mut h));
        assert!(t.contains(&format!("Tắt {n}?")), "row {i}: {t:?}");
    }
}

#[test]
fn loaded_the_search_field_opens_the_palette() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    click(&mut h, egui::pos2(400.0, 63.0));
    assert_eq!(route(&h), Route::Palette);
}

// ------------------------------------------------------------------------------- state of values

fn with_rows(rows: Vec<kit_app::sample::loaded::Row>) -> Vec<String> {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    h.state_mut()
        .state
        .data
        .sample
        .as_mut()
        .unwrap()
        .loaded
        .rows = rows;
    texts(&frame(&mut h))
}

fn row(kind: &str, name: &str, scope: &str, tokens: Option<u64>) -> kit_app::sample::loaded::Row {
    kit_app::sample::loaded::Row {
        kind: kind.into(),
        name: name.into(),
        scope: scope.into(),
        tokens,
        used: 0,
        sessions: 5,
        ambiguous: false,
        controllable: "yes".into(),
    }
}

#[test]
fn loaded_an_unmeasured_item_says_so_and_never_shows_zero_tokens() {
    let t = with_rows(vec![
        row("mcp", "alpha", "user", None),
        row("skill", "b", "user", Some(300)),
    ]);
    assert!(t.contains(&"chưa đo".to_string()), "{t:?}");
    assert!(t.contains(&"+0.3k".to_string()));
    assert!(!t
        .iter()
        .any(|s| s.contains("+0.0k") || s == "0" || s.contains("$-0.00")));
}

#[test]
fn loaded_an_ambiguous_name_says_so_and_turn_off_is_disabled() {
    let mut r = row("mcp", "my-server", "user", Some(500));
    r.ambiguous = true;
    let mut h = harness(&sample_cfg(), Route::Loaded);
    h.state_mut()
        .state
        .data
        .sample
        .as_mut()
        .unwrap()
        .loaded
        .rows = vec![r];
    let list = frame(&mut h);
    let t = texts(&list);
    assert!(t.iter().any(|s| s.starts_with("ambiguous name")), "{t:?}");
    let b = button(&list, "Turn off");
    assert_eq!(b.fill, Some([243, 236, 224]), "a disabled button is muted");
    click(&mut h, center(&b));
    assert_eq!(
        route(&h),
        Route::Loaded,
        "a click on a disabled button does nothing"
    );
}

#[test]
fn loaded_a_scope_the_command_does_not_take_cannot_be_turned_off_from_here() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    h.state_mut()
        .state
        .data
        .sample
        .as_mut()
        .unwrap()
        .loaded
        .rows = vec![row("plugin", "managed-one", "managed", Some(400))];
    let list = frame(&mut h);
    assert!(texts(&list).iter().any(|s| s.contains("phạm vi managed")));
    click(&mut h, center(&button(&list, "Turn off")));
    assert_eq!(route(&h), Route::Loaded);
}

#[test]
fn loaded_the_sentence_under_the_list_counts_the_used_items() {
    let d = sample::build().loaded;
    assert_eq!(
        screen::note(&d),
        "28 mục đang dùng nằm ở tab Tất cả. Chín mục trên cộng lại tốn 6.9k tokens mỗi lần bắt đầu phiên."
    );
    assert_eq!(screen::fmt_k(7), "7");
    assert_eq!(screen::fmt_k(3_400), "3.4k");
    assert_eq!(screen::fmt_limit(25_000), "25k");
}

#[test]
fn loaded_an_empty_list_shows_the_state_card_not_zeros() {
    let mut h = harness(&sample_cfg(), Route::Loaded);
    *h.state_mut().state.data.sample.as_mut().unwrap() = {
        let mut s = sample::build();
        s.loaded = Data::default();
        s
    };
    let t = texts(&frame(&mut h));
    assert!(t.contains(&"Dự án trống".to_string()), "{t:?}");
    assert!(!t.iter().any(|s| s == "0" || s.contains("0 chưa dùng")));
}

// -------------------------------------------------------------------------------------- real data

/// `kanban-kit usage loaded --json` for the same HOME, project and transcripts.
fn cli_loaded(sb: &Sandbox) -> serde_json::Value {
    let out = std::process::Command::new(real_kit())
        .args([
            "usage",
            "loaded",
            "--json",
            "--no-index",
            "--projects",
            &fixture_abs(),
        ])
        .current_dir(&sb.project)
        .output()
        .expect("kanban-kit runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("json")
}

#[test]
fn loaded_real_data_shows_the_numbers_of_the_cli() {
    let sb = Sandbox::new();
    let cli = cli_loaded(&sb);
    let want_loaded = cli["loaded"].as_u64().unwrap();
    let want_unused = cli["unused"].as_u64().unwrap();
    assert!(want_loaded >= 4 && want_unused >= 1, "{cli}");
    let sum: u64 = cli["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["used"] == 0)
        .map(|i| i["est_tokens"].as_u64().unwrap())
        .sum();
    let list = drawn(&sb.config(), Route::Loaded);
    let t = texts(&list);
    assert!(t.contains(&want_loaded.to_string()), "{t:?}");
    assert!(t.contains(&format!("{want_unused} chưa dùng")), "{t:?}");
    // a total that leaves unmeasured items out (an MCP server has no size) says so with a plus
    let partial = cli["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["used"] == 0 && i["est_tokens"] == 0);
    let plus = if partial { "+" } else { "" };
    assert!(
        t.contains(&format!("{}{plus} tokens", screen::fmt_k(sum))),
        "{t:?}"
    );
    // every item the CLI lists is a row, with the tokens the CLI gives
    for i in cli["items"].as_array().unwrap() {
        assert!(
            t.contains(&i["name"].as_str().unwrap().to_string()),
            "{t:?}"
        );
    }
    // an item with no measured size says so, never 0
    assert!(t.contains(&"chưa đo".to_string()));
    assert!(!t
        .iter()
        .any(|s| s.contains("$-0.00") || s.contains("NaN") || s.contains("panicked")));
    // the sample pill is not shown for real data
    assert!(!t.contains(&"Sample data".to_string()));
}

#[test]
fn loaded_real_data_picture_is_written_by_the_binary() {
    let sb = Sandbox::new();
    let dir = tempfile::tempdir().unwrap();
    let o = app(&[
        "--projects",
        FIXTURE,
        "--no-index",
        "--project-dir",
        sb.project.to_str().unwrap(),
        "--screen",
        "Loaded",
        "--shot",
        dir.path().to_str().unwrap(),
    ]);
    // no GPU adapter on this machine (a CI runner): the picture cannot be drawn, the text can
    if o.status.code() != Some(0) {
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(kit_app::shot::is_no_adapter(&err), "{err}");
        return;
    }
    assert!(dir.path().join("Loaded.png").is_file());
    let o = app(&[
        "--projects",
        FIXTURE,
        "--no-index",
        "--project-dir",
        sb.project.to_str().unwrap(),
        "--screen",
        "Loaded",
        "--dump-text",
    ]);
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("legacy-deploy-v1") && out.contains("computer-use"),
        "{out}"
    );
}

#[test]
fn loaded_an_empty_folder_shows_the_empty_state_card() {
    let sb = Sandbox::new();
    let empty = tempfile::tempdir().unwrap();
    let cfg = kit_app::cli::Config {
        projects: Some(empty.path().to_path_buf()),
        ..sb.config()
    };
    let list = drawn(&cfg, Route::Loaded);
    let t = texts(&list);
    assert!(t.contains(&"Dự án trống".to_string()), "{t:?}");
    assert!(t.iter().any(|s| s.starts_with("Chưa có phiên nào")));
    assert!(!t.iter().any(|s| s == "0"));
    assert!(!t.contains(&"Turn off".to_string()));
    assert_eq!(
        kit_app::widgets::record::cards(&list).len(),
        1,
        "one state card"
    );
}

#[test]
fn loaded_a_folder_that_cannot_be_read_says_what_to_do() {
    let sb = Sandbox::new();
    let cfg = kit_app::cli::Config {
        projects: Some(sb.dir.path().join("nope")),
        ..sb.config()
    };
    // a missing folder is an empty history, not an error text
    let t = texts(&drawn(&cfg, Route::Loaded));
    assert!(t.contains(&"Dự án trống".to_string()));
    assert!(!t
        .iter()
        .any(|s| s.contains("os error") || s.contains("No such file")));
}

#[test]
fn loaded_when_no_unused_item_was_measured_the_tile_says_so_not_zero() {
    let t = with_rows(vec![row("mcp", "alpha", "user", None)]);
    assert!(t.contains(&"chưa đo".to_string()), "{t:?}");
    assert!(
        !t.iter().any(|s| s == "0 tokens" || s.contains("tốn 0")),
        "{t:?}"
    );
    assert!(
        t.iter().any(|s| s.contains("chưa đo được số token")),
        "{t:?}"
    );
}

#[test]
fn loaded_a_total_that_leaves_unmeasured_items_out_says_at_least() {
    let t = with_rows(vec![
        row("mcp", "alpha", "user", None),
        row("skill", "b", "user", Some(300)),
    ]);
    assert!(t.contains(&"0.3k+ tokens".to_string()), "{t:?}");
    assert!(
        t.iter()
            .any(|s| s.contains("tốn ít nhất 0.3k tokens") && s.contains("1 mục chưa đo")),
        "{t:?}"
    );
}
