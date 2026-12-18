//! The usage and cost screen (KAK-33): board strings, controls, visuals, element conformance,
//! real data and the empty folder. Everything is headless: `egui_kittest` harnesses and the
//! binary's `--dump-text`; no window opens (the helper below refuses any other arguments).

use kit_app::app::App;
use kit_app::cli::Config;
use kit_app::design_test;
use kit_app::sample;
use kit_app::sample::usage::{Data, Day, Row};
use kit_app::screens::usage as screen;
use kit_app::state::Route;
use kit_app::widgets::record::{self, Element};
use kit_app::{cli, shot, state, theme, widgets};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const FIXTURE: &str = "../kit-usage/tests/fixtures/home/.claude/projects";

fn sample_cfg() -> Config {
    Config {
        sample: true,
        ..Default::default()
    }
}

fn drawn(cfg: &Config) -> Vec<Element> {
    shot::draw(cfg, Route::Usage, false)
        .expect("the screen draws")
        .elements
}

fn texts(list: &[Element]) -> Vec<String> {
    record::texts(list)
}

/// The binary, headless only: refuses an argument list that could open a window.
fn app(args: &[&str]) -> Output {
    assert!(
        args.contains(&"--dump-text") || args.contains(&"--shot"),
        "refusing to start the app without a headless flag: {args:?}"
    );
    Command::new(env!("CARGO_BIN_EXE_kanban-kit-app"))
        .args(args)
        .output()
        .expect("the binary runs")
}

fn board_strings() -> Vec<String> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("design/strings/Usage.json");
    let text = std::fs::read_to_string(p).expect("strings file");
    serde_json::from_str(&text).expect("strings json")
}

// ------------------------------------------------------------------------------------- strings

#[test]
fn usage_has_every_board_string() {
    let have: Vec<String> = texts(&drawn(&sample_cfg()))
        .iter()
        .map(|s| s.to_lowercase())
        .collect();
    let missing: Vec<String> = board_strings()
        .into_iter()
        .filter(|s| !have.contains(&s.to_lowercase()))
        .collect();
    assert!(missing.is_empty(), "board strings not drawn: {missing:?}");
}

#[test]
fn usage_dump_text_of_the_binary_has_every_board_string_and_the_totals() {
    let o = app(&["--sample", "--screen", "Usage", "--dump-text"]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_lowercase();
    let lines: Vec<&str> = out.lines().collect();
    for s in board_strings() {
        assert!(lines.contains(&s.to_lowercase().as_str()), "missing {s:?}");
    }
    assert!(out.contains("24.6m") && out.contains("$38.40"));
}

#[test]
fn usage_sample_rows_add_up_to_the_totals() {
    let d = sample::usage::data();
    for rows in [&d.agents, &d.models] {
        assert_eq!(rows.iter().map(|r| r.tokens).sum::<u64>(), 24_600_000);
        let cost: f64 = rows.iter().filter_map(|r| r.cost).sum();
        assert_eq!(format!("{cost:.2}"), "38.40");
    }
    assert_eq!(screen::fmt_tokens(d.total_tokens), "24.6M");
    assert_eq!(screen::fmt_usd(d.total_cost.unwrap()), "$38.40");
}

// ------------------------------------------------------------------------------------ controls

fn harness(cfg: &Config) -> egui_kittest::Harness<'static, App> {
    record::begin();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 810.0))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .allow_missing_glyphs()
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(300)
        .with_context_setup(shot::setup)
        .build_ui_state(
            |ui, app: &mut App| {
                record::restart();
                app.draw(ui);
            },
            App::new(cfg, Route::Usage),
        );
    h.run();
    h
}

fn frame(h: &mut egui_kittest::Harness<'static, App>) -> Vec<Element> {
    // run until the animations are over, then read the last frame
    h.run_steps(150);
    let list = record::take();
    record::begin();
    h.run_steps(1);
    let list2 = record::take();
    record::begin();
    if list2.is_empty() {
        list
    } else {
        list2
    }
}

fn click(h: &mut egui_kittest::Harness<'static, App>, pos: egui::Pos2) {
    h.event(egui::Event::PointerMoved(pos));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        });
        h.run_steps(2);
    }
}

fn cell_center(list: &[Element], label: &str) -> egui::Pos2 {
    let e = list
        .iter()
        .find(|e| e.kind == "tab" && e.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("no switch cell {label}"));
    egui::pos2(e.x + e.w / 2.0, e.y + e.h / 2.0)
}

/// The first header cell of the chart card's table (or the chart title in the Day view).
fn first_header(list: &[Element]) -> String {
    let chart = list
        .iter()
        .find(|e| e.kind == "card" && e.x < 300.0 && e.y < 250.0)
        .expect("the chart card");
    list.iter()
        .filter(|e| e.kind == "cell" || (e.kind == "text" && e.size == 18.0))
        .filter(|e| {
            e.x >= chart.x && e.x < chart.x + chart.w && e.y >= chart.y && e.y < chart.y + chart.h
        })
        .min_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap())
        .and_then(|e| e.text.clone())
        .expect("a header in the chart card")
}

fn first_table_header(list: &[Element]) -> String {
    let chart = list
        .iter()
        .find(|e| e.kind == "card" && e.x < 300.0 && e.y < 250.0)
        .expect("the chart card");
    // the shared table draws its header cells as text at 14 px semibold
    list.iter()
        .filter(|e| e.kind == "text" && e.size == 14.0 && e.weight == 600)
        .filter(|e| {
            e.x >= chart.x && e.x < chart.x + chart.w && e.y >= chart.y && e.y < chart.y + chart.h
        })
        .min_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap())
        .and_then(|e| e.text.clone())
        .expect("a table header in the chart card")
}

#[test]
fn usage_control_agent_shows_the_agent_table() {
    let mut h = harness(&sample_cfg());
    let list = frame(&mut h);
    assert_eq!(first_header(&list), "Tokens theo ngày (theo model)");
    click(&mut h, cell_center(&list, "Agent"));
    let list = frame(&mut h);
    assert_eq!(first_table_header(&list), "Agent");
    assert!(texts(&list).contains(&"Tokens theo agent".to_string()));
    assert_eq!(h.state().state.route, Route::Usage);
}

#[test]
fn usage_control_model_shows_the_model_table() {
    let mut h = harness(&sample_cfg());
    let list = frame(&mut h);
    click(&mut h, cell_center(&list, "Model"));
    let list = frame(&mut h);
    assert_eq!(first_table_header(&list), "Model");
    assert!(texts(&list).contains(&"Tokens theo model".to_string()));
}

#[test]
fn usage_control_day_brings_the_chart_back() {
    let mut h = harness(&sample_cfg());
    let list = frame(&mut h);
    click(&mut h, cell_center(&list, "Model"));
    let list = frame(&mut h);
    click(&mut h, cell_center(&list, "Day"));
    let list = frame(&mut h);
    assert_eq!(first_header(&list), "Tokens theo ngày (theo model)");
}

#[test]
fn usage_control_has_no_project_or_session_button() {
    let mut h = harness(&sample_cfg());
    let list = frame(&mut h);
    for gone in ["Project", "Session"] {
        assert!(
            !list
                .iter()
                .any(|e| e.kind == "tab" && e.text.as_deref() == Some(gone)),
            "the {gone} button is gone: the project filter and the Sessions screen replace it"
        );
    }
    for left in ["Agent", "Model", "Day"] {
        cell_center(&list, left);
    }
}

/// The element of the recorded list with this kind and text.
fn find_text<'a>(list: &'a [Element], kind: &str, text: &str) -> &'a Element {
    list.iter()
        .find(|e| e.kind == kind && e.text.as_deref() == Some(text))
        .unwrap_or_else(|| panic!("no {kind} {text:?} on the screen"))
}

/// True when some recorded text starts with `prefix`.
fn has_text_starting(list: &[Element], prefix: &str) -> bool {
    list.iter()
        .any(|e| e.text.as_deref().is_some_and(|t| t.starts_with(prefix)))
}

#[test]
fn usage_project_filter_narrows_every_number_and_all_brings_them_back() {
    let mut h = harness(&sample_cfg());
    let list = frame(&mut h);
    assert!(has_text_starting(&list, "24.6M tokens"));
    let button = find_text(&list, "button", "Dự án: Tất cả");
    click(
        &mut h,
        egui::pos2(button.x + button.w / 2.0, button.y + button.h / 2.0),
    );
    // the menu lists "all" and the five projects, each with its tokens
    let list = frame(&mut h);
    for name in [
        "Tất cả dự án",
        "kanban-agent-kit",
        "api-gateway",
        "ml-notebooks",
        "docs-site",
        "infra-terraform",
    ] {
        find_text(&list, "menuitem", name);
    }
    let item = find_text(&list, "menuitem", "kanban-agent-kit");
    click(
        &mut h,
        egui::pos2(item.x + item.w / 2.0, item.y + item.h / 2.0),
    );
    assert_eq!(
        h.state().state.filters.project.as_deref(),
        Some("kanban-agent-kit")
    );
    let list = frame(&mut h);
    assert!(
        has_text_starting(&list, "11.2M tokens"),
        "the total is the project's"
    );
    let button = find_text(&list, "button", "Dự án: kanban-agent-kit");
    // the menu closed on the choice: no item is left
    assert!(!list.iter().any(|e| e.kind == "menuitem"));
    click(
        &mut h,
        egui::pos2(button.x + button.w / 2.0, button.y + button.h / 2.0),
    );
    let list = frame(&mut h);
    let all = find_text(&list, "menuitem", "Tất cả dự án");
    click(&mut h, egui::pos2(all.x + all.w / 2.0, all.y + all.h / 2.0));
    assert_eq!(h.state().state.filters.project, None);
    let list = frame(&mut h);
    assert!(has_text_starting(&list, "24.6M tokens"));
}

#[test]
fn usage_control_day_bar_hover_shows_tokens_and_cost() {
    let mut h = harness(&sample_cfg());
    let list = frame(&mut h);
    let bar = list
        .iter()
        .find(|e| e.name.as_deref() == Some("day-bar 2026-12-14"))
        .expect("the bar of the last day");
    h.event(egui::Event::PointerMoved(egui::pos2(
        bar.x + bar.w / 2.0,
        bar.y + bar.h / 2.0,
    )));
    h.run_steps(4);
    let list = record::take();
    record::begin();
    let tip = list
        .iter()
        .find(|e| e.kind == "tooltip")
        .and_then(|e| e.text.clone())
        .expect("a tooltip while the pointer is on the bar");
    assert!(
        tip.contains("6.3M tokens") && tip.contains("$9.91"),
        "{tip}"
    );
    assert!(tip.contains("T2"), "{tip}");
}

#[test]
fn usage_control_search_opens_the_palette() {
    let mut h = harness(&sample_cfg());
    frame(&mut h);
    click(&mut h, egui::pos2(468.0, 63.0));
    h.run_steps(3);
    assert_eq!(h.state().state.route, Route::Palette);
}

// ------------------------------------------------------------------------- visuals and elements

#[test]
fn usage_draws_every_board_visual() {
    design_test::assert_draws_every_visual("Usage");
    // the ring of the board is drawn as its `89 percent` picture
    let list = drawn(&sample_cfg());
    assert!(list
        .iter()
        .any(|e| e.kind == "icon" && e.name.as_deref() == Some("89 percent") && e.w == 140.0));
    // every animation of the board that this screen draws has its duration and easing here
    let src = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("design/source/Usage.dc.html"),
    )
    .expect("board source");
    for (name, secs, delay) in [
        ("nb-up", screen::BAR_UP_SECONDS, 0.0),
        ("nb-grow", screen::METER_GROW_SECONDS, 0.0),
        (
            "nb-ringdraw",
            screen::RING_DRAW_SECONDS,
            screen::RING_DRAW_DELAY,
        ),
    ] {
        let rule = src
            .lines()
            .find(|l| l.contains(&format!("animation:{name} ")))
            .unwrap_or_else(|| panic!("no rule for {name} in the board source"));
        let want = if delay > 0.0 {
            format!("animation:{name} {secs}s cubic-bezier(.2,.8,.2,1) {delay}s")
        } else {
            format!(
                "animation:{name} {}s cubic-bezier(.2,.8,.2,1)",
                format!("{secs}").replace("0.", ".")
            )
        };
        assert!(
            rule.contains(&want),
            "{name}: board has `{rule}`, the app has `{want}`"
        );
    }
    assert!((screen::BAR_DELAY_STEP - 0.05).abs() < 1e-6);
}

#[test]
fn usage_matches_board_elements() {
    let r = design_test::match_elements(&design_test::load_board("Usage"), &drawn(&sample_cfg()));
    println!(
        "Usage element match: {}/{} ({:.1} per cent); unmatched: {:#?}",
        r.matched,
        r.total,
        r.ratio() * 100.0,
        r.unmatched
    );
    design_test::assert_report("Usage", &r, design_test::MIN_MATCHED);
}

// ----------------------------------------------------------------------------- state of values

fn custom(d: Data) -> Config {
    // the screen reads the sample from the app state: put `d` in it
    let mut cfg = sample_cfg();
    cfg.sample = true;
    CUSTOM.with(|c| *c.borrow_mut() = Some(d));
    cfg
}

thread_local! {
    static CUSTOM: std::cell::RefCell<Option<Data>> = const { std::cell::RefCell::new(None) };
}

fn drawn_with(d: Data) -> Vec<Element> {
    let cfg = custom(d.clone());
    let mut app = App::new(&cfg, Route::Usage);
    app.state.data.sample.as_mut().unwrap().usage = d;
    record::begin();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 810.0))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .allow_missing_glyphs()
        .with_max_steps(300)
        .with_context_setup(shot::setup)
        .build_ui_state(
            |ui, app: &mut App| {
                record::restart();
                app.draw(ui);
            },
            app,
        );
    let _ = h.run_ok();
    drop(h);
    record::take()
}

fn day(label: &str, date: &str, t: [u64; 4]) -> Day {
    Day {
        label: label.into(),
        date: date.into(),
        tokens: t,
        cost: Some(1.0),
    }
}

#[test]
fn usage_a_model_not_in_the_price_table_says_not_priced_and_the_total_counts_it() {
    let mut d = sample::usage::data();
    d.models[2].cost = None;
    d.total_cost = Some(36.0);
    d.unpriced_sessions = 1;
    let t = texts(&drawn_with(d));
    assert!(t.contains(&"not priced".to_string()), "{t:?}");
    assert!(t.iter().any(|s| s.contains("1 phiên not priced")), "{t:?}");
    assert!(!t.iter().any(|s| s.contains("$-0.00") || s.contains("NaN")));
}

#[test]
fn usage_a_subagent_estimate_is_marked_est() {
    let mut d = sample::usage::data();
    d.agents[1].estimate = true;
    let t = texts(&drawn_with(d));
    assert!(t.contains(&"$5.80 est.".to_string()), "{t:?}");
    assert!(t.contains(&"$21.10".to_string()));
}

#[test]
fn usage_an_unsplit_cache_write_says_5m_1h_not_recorded() {
    let mut d = sample::usage::data();
    d.cache_split_recorded = false;
    let t = texts(&drawn_with(d));
    assert!(t.iter().any(|s| s.contains("5m/1h not recorded")), "{t:?}");
}

#[test]
fn usage_compactions_not_recorded_is_not_zero() {
    let mut d = sample::usage::data();
    d.compactions = None;
    let t = texts(&drawn_with(d));
    assert!(
        t.iter().any(|s| s.contains("compact: not recorded")),
        "{t:?}"
    );
    let mut d = sample::usage::data();
    d.compactions = Some(0);
    let t = texts(&drawn_with(d));
    assert!(t.iter().any(|s| s.contains("compact 0 lần")), "{t:?}");
}

#[test]
fn usage_a_day_without_sessions_is_an_empty_bar_with_its_label() {
    let mut d = sample::usage::data();
    d.days[3] = day("T6", "2026-12-11", [0; 4]);
    let list = drawn_with(d);
    assert!(texts(&list).contains(&"T6".to_string()));
    let bar = list
        .iter()
        .find(|e| e.name.as_deref() == Some("day-bar 2026-12-11"))
        .expect("an outline for the empty day");
    assert!(
        bar.h <= 8.5 && bar.h >= 6.0,
        "a hollow stub, not a slab: {}",
        bar.h
    );
}

#[test]
fn usage_zero_tokens_and_no_cache_never_print_nan_or_a_bare_zero_percent() {
    let mut d = sample::usage::data();
    d.cache_hit = None;
    d.saved_usd = None;
    d.total_tokens = 1;
    for day in &mut d.days {
        day.tokens = [0; 4];
        day.cost = None;
    }
    let t = texts(&drawn_with(d));
    assert!(
        !t.iter().any(|s| s.contains("NaN") || s.contains("inf")),
        "{t:?}"
    );
    assert!(t.contains(&"—".to_string()));
}

#[test]
fn usage_a_running_session_is_named_in_the_subtitle() {
    let d = sample::usage::data();
    assert_eq!(
        screen::subtitle(&d),
        "24.6M tokens · $38.40 (chưa gồm phiên đang chạy 3f9a21)"
    );
    let mut d = d;
    d.running.clear();
    assert_eq!(screen::subtitle(&d), "24.6M tokens · $38.40");
}

// -------------------------------------------------------------------------------- real data

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE)
}

fn fixture_index() -> kit_usage::index::Index {
    let mut idx = kit_usage::index::Index {
        version: kit_usage::index::INDEX_VERSION,
        ..Default::default()
    };
    idx.refresh(&fixture_root()).expect("fixtures readable");
    idx
}

const NOW: &str = "2027-06-01T00:00:00Z";

#[test]
fn usage_real_data_equals_the_report_the_cli_prints() {
    use kit_usage::report;
    let idx = fixture_index();
    let d = screen::from_index(&idx, NOW, true);
    let t = report::totals_at(&idx, true, NOW, 120);
    let c = report::cost_totals(&idx, NOW, 120, true);
    // by model and by agent: tokens and cost as `usage report --by model|agent --json`
    for (rows, tokens, cost) in [
        (&d.models, &t.by_model, &c.by_model),
        (&d.agents, &t.by_agent, &c.by_agent),
    ] {
        assert_eq!(
            rows.len(),
            tokens.values().filter(|m| m.total() > 0).count()
        );
        for r in rows {
            assert_eq!(r.tokens, tokens[&r.name].total(), "{}", r.name);
            assert_eq!(
                r.cost,
                cost.get(&r.name).and_then(|g| g.cost_usd),
                "{}",
                r.name
            );
        }
    }
    // by day: the chart's days are the report's days
    for day in &d.days {
        let want = t.by_day.get(&day.date).map(|m| m.total()).unwrap_or(0);
        assert_eq!(day.total(), want, "{}", day.date);
    }
    // cache and compactions
    let read: u64 = t.by_model.values().map(|m| m.cache_read).sum();
    let write: u64 = t.by_model.values().map(|m| m.cache_write()).sum();
    assert_eq!((d.cache_read, d.cache_write), (read, write));
    let rows = report::sessions(&idx, NOW, 120);
    let compactions: u64 = rows
        .iter()
        .filter(|s| !s.running)
        .map(|s| s.compactions)
        .sum();
    assert_eq!(d.compactions, Some(compactions));
    assert!(d.total_tokens > 0);
}

#[test]
fn usage_real_data_screen_shows_those_numbers_and_no_raw_error() {
    let o = app(&[
        "--projects",
        fixture_root().to_str().unwrap(),
        "--no-index",
        "--screen",
        "Usage",
        "--dump-text",
    ]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    let d = screen::from_index(&fixture_index(), &screen::now_iso(), false);
    assert!(out.contains(&screen::fmt_tokens(d.total_tokens)), "{out}");
    assert!(out.lines().any(|l| l == "Theo model") && out.lines().any(|l| l == "Theo agent"));
    for bad in ["$-0.00", "NaN", "panicked", "Error", "os error"] {
        assert!(!out.contains(bad), "{bad} in {out}");
    }
    assert!(!out.lines().any(|l| l == "Sample data"));
}

#[test]
fn usage_empty_folder_shows_the_empty_state_card_not_zeros() {
    let dir = tempfile::tempdir().unwrap();
    let o = app(&[
        "--projects",
        dir.path().to_str().unwrap(),
        "--no-index",
        "--screen",
        "Usage",
        "--dump-text",
    ]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(out.lines().any(|l| l == "Dự án trống"), "{out}");
    assert!(out.contains("Chưa có phiên nào"), "{out}");
    assert!(!out.contains("$0.00") && !out.contains("0.0M"), "{out}");
    // and the picture the same command writes, when a GPU renderer exists, is the empty state too
    let shots = tempfile::tempdir().unwrap();
    let o = app(&[
        "--projects",
        dir.path().to_str().unwrap(),
        "--no-index",
        "--screen",
        "Usage",
        "--shot",
        shots.path().to_str().unwrap(),
    ]);
    if o.status.code() == Some(1)
        && String::from_utf8_lossy(&o.stderr)
            .to_lowercase()
            .contains("adapter")
    {
        eprintln!("skipped: no GPU adapter for the headless renderer on this machine");
        return;
    }
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(shots.path().join("Usage.png").exists());
}

#[test]
fn usage_a_missing_folder_is_the_empty_state_too() {
    let dir = tempfile::tempdir().unwrap();
    let gone = dir.path().join("nope");
    let o = app(&[
        "--projects",
        gone.to_str().unwrap(),
        "--no-index",
        "--screen",
        "Usage",
        "--dump-text",
    ]);
    assert_eq!(o.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&o.stdout).contains("Dự án trống"));
}

#[test]
fn usage_the_data_has_one_drawing_path() {
    // real data goes through the same drawing as the sample: put the data derived from the
    // fixtures into the sample slot and the screen shows its numbers and names
    let d = screen::from_index(&fixture_index(), NOW, true);
    let t = texts(&drawn_with(d.clone()));
    assert!(t.contains(&screen::subtitle(&d)), "{t:?}");
    assert!(t.contains(&"Theo agent".to_string()));
    for m in d.models.iter().take(1) {
        assert!(
            t.iter()
                .any(|s| s.starts_with(&m.name[..8.min(m.name.len())])),
            "{t:?}"
        );
    }
    let _ = (
        cli::USAGE,
        state::Route::Usage,
        theme::INK,
        widgets::record::active(),
        Row::default(),
    );
}

// ---------------------------------------------------------------------------------- animations

#[test]
fn usage_animation_timing_is_the_boards() {
    // bars: nb-up .7 s, 0.05 s later for each bar; meters: nb-grow .8 s; ring: nb-ringdraw 1 s after 1.1 s
    let bar = |t: f32, i: usize| {
        screen::anim(t, i as f32 * screen::BAR_DELAY_STEP, screen::BAR_UP_SECONDS)
    };
    assert!(bar(0.0, 0).abs() < 1e-3);
    assert!(bar(0.05, 1).abs() < 1e-3, "bar 1 starts 0.05 s late");
    assert!(
        bar(0.2, 0) > bar(0.2, 6),
        "the first bar is ahead of the last"
    );
    assert!((bar(0.7, 0) - 1.0).abs() < 1e-3);
    assert!(
        (bar(0.7 + 0.3, 6) - 1.0).abs() < 1e-3,
        "bar 6 ends at 0.3 + 0.7 s"
    );
    assert!(
        bar(0.35, 0) > 0.7,
        "front-loaded cubic-bezier(.2,.8,.2,1): past 70% at half time"
    );
    let meter = |t: f32| screen::anim(t, 0.0, screen::METER_GROW_SECONDS);
    assert!(meter(0.0).abs() < 1e-3);
    assert!((meter(0.8) - 1.0).abs() < 1e-3 && meter(0.4) < 1.0);
    let ring = |t: f32| screen::anim(t, screen::RING_DRAW_DELAY, screen::RING_DRAW_SECONDS);
    assert!(ring(1.0).abs() < 1e-3, "nothing before 1.1 s");
    assert!(ring(1.6) > 0.5 && ring(1.6) < 1.0);
    assert!((ring(2.1) - 1.0).abs() < 1e-3);
}

/// What each frame of the sample screen drew: the heights of the seven bars and the arc, frame
/// by frame from the first (1/60 s apart). The harness settles for up to 400 frames when it
/// starts, so every frame is kept as it is drawn.
fn frames(reduce: bool) -> Vec<(Vec<f32>, f32)> {
    let mut app = App::new(&sample_cfg(), Route::Usage);
    app.state.settings.reduce_motion = reduce;
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 810.0))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .allow_missing_glyphs()
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(400)
        .with_context_setup(shot::setup)
        .build_ui_state(
            |ui, state: &mut (App, Vec<(Vec<f32>, f32)>)| {
                record::begin();
                state.0.draw(ui);
                let list = record::take();
                let bars = named(&list, "drawn-bar ").iter().map(|e| e.h).collect();
                state.1.push((bars, arc(&list)));
            },
            (app, Vec::new()),
        );
    h.run_steps(5);
    let out = h.state().1.clone();
    out
}

fn named(list: &[Element], prefix: &str) -> Vec<Element> {
    list.iter()
        .filter(|e| e.name.as_deref().is_some_and(|n| n.starts_with(prefix)))
        .cloned()
        .collect()
}

fn arc(list: &[Element]) -> f32 {
    named(list, "drawn-arc ")[0]
        .name
        .as_deref()
        .unwrap()
        .trim_start_matches("drawn-arc ")
        .parse()
        .unwrap()
}

#[test]
fn usage_bars_grow_from_the_bottom_and_the_ring_draws_late() {
    let f = frames(false);
    assert!(f.len() > 131, "frames drawn: {}", f.len());
    // frame k is k/60 s after the first
    let (start, mid, end) = (&f[0], &f[12], f.last().unwrap());
    assert!(
        start.0.iter().all(|h| *h < 1.0),
        "no bar has started at the first frame: {:?}",
        start.0
    );
    assert!(
        mid.0[0] > 0.0 && mid.0.iter().zip(&end.0).all(|(m, e)| m <= e),
        "{:?} {:?}",
        mid.0,
        end.0
    );
    assert!(
        mid.0[0] / end.0[0] > mid.0[6] / end.0[6],
        "the first bar is ahead of the last"
    );
    // the end state is the board's: the tallest bar is 80 per cent of the plot, 176.5 px
    assert!((end.0[6] - 176.5).abs() < 2.0, "{:?}", end.0);
    // the arc: nothing before 1.1 s (frame 66), complete 1 s later (frame 126)
    assert_eq!(f[0].1, 0.0);
    assert!(f[60].1 < 0.001, "still nothing at 1.0 s: {}", f[60].1);
    assert!(f[96].1 > 0.1 && f[96].1 < end.1, "{}", f[96].1);
    assert!((end.1 - 0.894).abs() < 0.01 && (f[130].1 - end.1).abs() < 0.001);
    // the animation settles: the last frames are the same
    assert_eq!(f[f.len() - 1], f[f.len() - 2]);
}

#[test]
fn usage_reduce_motion_shows_the_end_state_at_once() {
    let now = &frames(true)[0];
    let end = frames(false).pop().unwrap();
    assert_eq!(now, &end, "the first frame is the end state");
}

// ------------------------------------------------------------- real data, the parts that matter

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst);
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

#[test]
fn usage_real_data_derives_totals_cache_effort_and_the_week_like_the_report() {
    use kit_usage::report;
    let idx = fixture_index();
    let d = screen::from_index(&idx, NOW, true);
    let c = report::cost_totals(&idx, NOW, 120, true);
    let t = report::totals_at(&idx, true, NOW, 120);
    // the total is the sum of the sessions' costs (by project) and the tokens of every model
    let cost: f64 = c.by_project.values().filter_map(|g| g.cost_usd).sum();
    assert!((d.total_cost.unwrap() - cost).abs() < 1e-9);
    assert_eq!(
        d.total_tokens,
        t.by_model.values().map(|m| m.total()).sum::<u64>()
    );
    assert_eq!(
        d.unpriced_sessions,
        c.by_project.values().map(|g| g.unpriced).sum::<usize>()
    );
    // cache hit = read / (input + read + write)
    let input: u64 = t.by_model.values().map(|m| m.input).sum();
    let sent = input + d.cache_read + d.cache_write;
    assert!((d.cache_hit.unwrap() - d.cache_read as f64 / sent as f64).abs() < 1e-12);
    assert!(d.saved_usd.is_some_and(|s| s >= 0.0));
    // the week: seven consecutive days ending at the newest day with data, each the report's day
    assert_eq!(d.days.len(), 7);
    let last = d.days.last().unwrap();
    assert_eq!(
        Some(last.date.as_str()),
        t.by_day.keys().next_back().map(String::as_str)
    );
    assert!(last.total() > 0);
    for w in d.days.windows(2) {
        assert_eq!(
            screen::epoch_of(&format!("{}T00:00:00Z", w[1].date)).unwrap()
                - screen::epoch_of(&format!("{}T00:00:00Z", w[0].date)).unwrap(),
            86_400
        );
    }
    assert!(
        d.days.iter().any(|x| x.total() == 0),
        "the fixtures leave gaps in the week"
    );
    assert_eq!(d.days[0].label, screen::weekday_label(&d.days[0].date));
    // effort: the share of the sessions that recorded one, as the sessions list says
    let rows = report::sessions(&idx, NOW, 120);
    let with: Vec<_> = rows
        .iter()
        .filter(|s| s.effort.as_deref().is_some_and(|e| !e.is_empty()))
        .collect();
    if with.is_empty() {
        assert!(d.effort.is_empty());
    } else {
        for (level, pct) in &d.effort {
            let n = with
                .iter()
                .filter(|s| s.effort.as_deref() == Some(level.as_str()))
                .count();
            assert_eq!(
                *pct,
                (n as f64 * 100.0 / with.len() as f64).round() as u32,
                "{level}"
            );
        }
    }
    // an old Claude Code wrote one cache-write total: the split is not recorded
    let unsplit = t.by_model.values().any(|m| m.cache_write_unsplit > 0);
    assert_eq!(d.cache_split_recorded, !unsplit);
}

#[test]
fn usage_a_running_session_is_left_out_and_named_and_the_sandbox_filter_follows_the_report() {
    use kit_usage::report;
    let idx = fixture_index();
    // the running fixture: 30 s after its last record it is running
    let rows = report::sessions(&idx, NOW, 120);
    let s = rows
        .iter()
        .find(|s| s.project_dir.contains("running"))
        .expect("the running fixture");
    let at = screen::epoch_of(s.last_ts.as_deref().unwrap()).unwrap() + 30;
    let now = screen::iso_of(at);
    let d = screen::from_index(&idx, &now, true);
    let short: String = s.session_id.chars().take(6).collect();
    assert_eq!(d.running, vec![short.clone()], "it is running and named");
    assert!(
        screen::subtitle(&d).contains(&format!("chưa gồm phiên đang chạy {short}")),
        "{}",
        screen::subtitle(&d)
    );
    // its tokens are in no number: with it finished the totals are larger by exactly its tokens
    let later = screen::from_index(&idx, NOW, true);
    assert!(later.running.is_empty());
    assert_eq!(later.total_tokens - d.total_tokens, s.tokens.total());
    let t = report::totals_at(&idx, true, &now, 120);
    assert_eq!(
        d.total_tokens,
        t.by_model.values().map(|m| m.total()).sum::<u64>()
    );
    // the sandbox filter: the totals are the report's with and without sandbox sessions
    let hidden = screen::from_index(&idx, NOW, false);
    let th = report::totals_at(&idx, false, NOW, 120);
    assert_eq!(
        hidden.total_tokens,
        th.by_model.values().map(|m| m.total()).sum::<u64>()
    );
    assert!(
        hidden.total_tokens < later.total_tokens,
        "the sandbox fixture is left out"
    );
}

#[test]
fn usage_a_session_with_a_model_that_has_no_price_is_counted_as_left_out() {
    // copy the session without a cost record and rename its model to one the price table lacks
    let work = tempfile::tempdir().unwrap();
    let dir = work.path().join("-fixture-nocost");
    copy_dir(&fixture_root().join("-fixture-nocost"), &dir);
    for e in std::fs::read_dir(&dir).unwrap().flatten() {
        let text = std::fs::read_to_string(e.path()).unwrap();
        std::fs::write(
            e.path(),
            text.replace("claude-sonnet-5-5", "mystery-model-9"),
        )
        .unwrap();
    }
    let d = screen::load(&screen::Source {
        projects: Some(work.path().to_path_buf()),
        index: None,
        no_index: true,
        include_sandbox: true,
    });
    assert_eq!(d.unpriced_sessions, 1);
    assert_eq!(
        d.total_cost, None,
        "nothing could be priced: not a bare $0.00"
    );
    assert!(d
        .models
        .iter()
        .any(|m| m.name == "mystery-model-9" && m.cost.is_none()));
    let s = screen::subtitle(&d);
    assert!(
        s.contains("1 phiên not priced") && s.contains("not priced"),
        "{s}"
    );
    assert!(!s.contains("$0.00") && !s.contains("$-0.00"), "{s}");
}

#[test]
fn usage_a_saved_index_keeps_the_history_of_deleted_transcripts_and_is_never_written() {
    let work = tempfile::tempdir().unwrap();
    let projects = work.path().join("projects");
    copy_dir(&fixture_root(), &projects);
    // index the copy, save it, then delete the transcripts (Claude Code cleans old ones up)
    let mut idx = kit_usage::index::Index {
        version: kit_usage::index::INDEX_VERSION,
        ..Default::default()
    };
    idx.refresh(&projects).unwrap();
    let saved = work.path().join("index.json");
    idx.save(&saved).unwrap();
    let before = screen::from_index(&idx, NOW, true);
    std::fs::remove_dir_all(&projects).unwrap();
    std::fs::create_dir_all(&projects).unwrap();
    let bytes = std::fs::read(&saved).unwrap();
    let d = screen::load(&screen::Source {
        projects: Some(projects.clone()),
        index: Some(saved.clone()),
        no_index: false,
        include_sandbox: true,
    });
    assert!(d.total_tokens > 0, "the saved history still counts");
    assert_eq!(d.total_tokens, before.total_tokens);
    assert_eq!(
        std::fs::read(&saved).unwrap(),
        bytes,
        "the index file is not written"
    );
    // a broken index is left where it is, not moved aside, and the transcripts are read afresh
    std::fs::write(&saved, b"{ not json").unwrap();
    copy_dir(&fixture_root(), &projects);
    let d = screen::load(&screen::Source {
        projects: Some(projects.clone()),
        index: Some(saved.clone()),
        no_index: false,
        include_sandbox: true,
    });
    assert!(d.total_tokens > 0);
    assert_eq!(std::fs::read(&saved).unwrap(), b"{ not json");
    assert!(
        !work.path().join("index.json.bad").exists(),
        "nothing is moved aside"
    );
}

#[test]
fn usage_real_data_is_read_again_after_a_minute() {
    let work = tempfile::tempdir().unwrap();
    let cfg = Config {
        projects: Some(work.path().to_path_buf()),
        no_index: true,
        ..Default::default()
    };
    record::begin();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 810.0))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .allow_missing_glyphs()
        .with_step_dt(1.0)
        .with_max_steps(5)
        .with_context_setup(shot::setup)
        .build_ui_state(
            |ui, app: &mut App| {
                record::restart();
                app.draw(ui);
            },
            App::new(&cfg, Route::Usage),
        );
    h.run_steps(2);
    assert!(texts(&record::take()).contains(&"Dự án trống".to_string()));
    record::begin();
    // a transcript appears
    copy_dir(&fixture_root(), work.path());
    h.run_steps(5);
    assert!(
        texts(&record::take()).contains(&"Dự án trống".to_string()),
        "not before a minute"
    );
    record::begin();
    h.run_steps(60);
    // the read runs on another thread: the next frames show it when it is done
    let mut t = texts(&record::take());
    for _ in 0..100 {
        if !t.contains(&"Dự án trống".to_string()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        record::begin();
        h.run_steps(1);
        t = texts(&record::take());
    }
    assert!(
        !t.contains(&"Dự án trống".to_string()),
        "read again after 60 s"
    );
    assert!(t.contains(&"Theo model".to_string()));
}

// -------------------------------------------------------------------- honest records, layout

#[test]
fn usage_drawn_text_sits_where_the_board_puts_it() {
    // the records name the board's boxes (a table cell, a 40 px span); the text drawn inside must
    // sit left, centred or right in it as the board does: check the drawn glyph boxes
    let list = drawn(&sample_cfg());
    let drawn_text = |s: &str| {
        list.iter()
            .filter(|e| e.kind == "text" && e.text.as_deref() == Some(s) && e.h <= 24.5)
            .min_by(|a, b| a.w.partial_cmp(&b.w).unwrap())
            .cloned()
            .unwrap_or_else(|| panic!("no drawn text {s:?}"))
    };
    // right-aligned: the share of the agent rows ends at the right edge of the 44 px span (x 1103)
    for s in ["46.3%", "21.1%", "5.7%"] {
        let e = drawn_text(s);
        assert!(
            (e.x + e.w - 1102.99).abs() < 1.5,
            "{s}: right edge {}",
            e.x + e.w
        );
    }
    // the effort percentages end at the card's inner right edge (x 1396)
    for s in ["54%", "31%", "15%"] {
        let e = list
            .iter()
            .find(|e| e.kind == "text" && e.text.as_deref() == Some(s) && e.x > 1100.0)
            .unwrap_or_else(|| panic!("no effort text {s}"));
        assert!(
            (e.x + e.w - 1395.98).abs() < 1.5,
            "{s}: right edge {}",
            e.x + e.w
        );
    }
    // day labels are centred under their bars; the 6.3M label over the tallest bar
    let bar = list
        .iter()
        .find(|e| e.name.as_deref() == Some("day-bar 2026-12-14"))
        .unwrap();
    for (s, cx) in [("T2", bar.x + bar.w / 2.0), ("6.3M", bar.x + bar.w / 2.0)] {
        let e = drawn_text(s);
        assert!(
            (e.x + e.w / 2.0 - cx).abs() < 1.5,
            "{s}: centre {} want {cx}",
            e.x + e.w / 2.0
        );
    }
    // table cells start at the left of their column and a text never leaves its card
    let cards: Vec<_> = list.iter().filter(|e| e.kind == "card").collect();
    for e in list
        .iter()
        .filter(|e| e.kind == "text" && e.y > 190.0 && e.x > 240.0)
    {
        let c = cards
            .iter()
            .find(|c| e.x >= c.x && e.x <= c.x + c.w && e.y >= c.y && e.y <= c.y + c.h)
            .unwrap_or_else(|| panic!("text {:?} is outside every card", e.text));
        assert!(
            e.x + e.w <= c.x + c.w + 0.5 && e.y + e.h <= c.y + c.h + 0.5,
            "{:?} leaves its card",
            e.text
        );
    }
}

#[test]
fn usage_nothing_leaves_its_card_at_the_smallest_window_and_with_long_real_names() {
    // the app's minimum is 1100 x 700 (the plan); the sample and a crowded real-style Data
    let mut crowded = sample::usage::data();
    crowded.cache_split_recorded = false;
    crowded.effort = (0..6).map(|i| (format!("level{i}"), 10)).collect();
    crowded.agents.push(Row {
        name: "an-agent-type-with-a-really-long-name-for-a-narrow-card".into(),
        tokens: 123_456_789_012,
        cost: Some(12345.67),
        estimate: true,
    });
    crowded.models[0].name = "claude-opus-4-1-20250805-with-more-text".into();
    for (label, data) in [("sample", sample::usage::data()), ("crowded", crowded)] {
        let mut cfg = sample_cfg();
        cfg.sample = true;
        let mut app = App::new(&cfg, Route::Usage);
        app.state.data.sample.as_mut().unwrap().usage = data;
        record::begin();
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1100.0, 700.0))
            .with_pixels_per_point(1.0)
            .with_theme(egui::Theme::Light)
            .allow_missing_glyphs()
            .with_max_steps(300)
            .with_context_setup(shot::setup)
            .build_ui_state(
                |ui, app: &mut App| {
                    record::restart();
                    app.draw(ui);
                },
                app,
            );
        let _ = h.run_ok();
        drop(h);
        let list = record::take();
        let cards: Vec<_> = list.iter().filter(|e| e.kind == "card").collect();
        assert_eq!(cards.len(), 5, "{label}");
        for e in list
            .iter()
            .filter(|e| e.kind == "text" && e.y > 190.0 && e.x > 240.0)
            // the rows of the two tables of crowded data are cut at their cards; the other cards
            // and the sample must hold everything
            .filter(|e| !(label == "crowded" && e.y > 460.0 && e.x < 880.0))
        {
            let c = cards
                .iter()
                .filter(|c| e.x >= c.x && e.x <= c.x + c.w && e.y >= c.y)
                .max_by(|a, b| a.y.partial_cmp(&b.y).unwrap())
                .unwrap_or_else(|| panic!("{label}: text {:?} is outside every card", e.text));
            // the two tables scroll: their rows are clipped, not drawn outside
            // and with 100 billion tokens a row may be wider than the card: it is cut at the card
            let table = std::ptr::eq(*c, cards[2]) || std::ptr::eq(*c, cards[3]);
            let scrolls = table;
            let cut = table && label == "crowded";
            assert!(
                (cut || e.x + e.w <= c.x + c.w - 4.0) && (scrolls || e.y + e.h <= c.y + c.h - 4.0),
                "{label}: {:?} ({}, {}, {}x{}) leaves its card ({}, {}, {}x{})",
                e.text,
                e.x,
                e.y,
                e.w,
                e.h,
                c.x,
                c.y,
                c.w,
                c.h
            );
        }
    }
}

// ------------------------------------------------------------------ round 1 of the tester

#[test]
fn usage_vietnamese_names_use_a_face_that_has_the_letters_and_a_running_only_folder_is_named() {
    // the monospace face has no Vietnamese letters: such a name is set in the sans face
    let mut d = sample::usage::data();
    d.agents[1].name = "Trợ lý kiểm duyệt".into();
    let list = drawn_with(d);
    let e = list
        .iter()
        .find(|e| e.text.as_deref() == Some("Trợ lý kiểm duyệt") && e.size == 14.0)
        .expect("the name is drawn");
    assert_eq!(e.font.as_deref(), Some("Be Vietnam Pro"));
    let e = list
        .iter()
        .find(|e| e.text.as_deref() == Some("main") && e.size == 14.0)
        .unwrap();
    assert_eq!(e.font.as_deref(), Some("JetBrains Mono"));
    // nothing but a running session: the card says so and names it
    let running_only = Data {
        running: vec!["026012".into()],
        ..Default::default()
    };
    let t = texts(&drawn_with(running_only));
    // (KAK-39: the card is the States board's "Chi phí đang tính", which names the session)
    assert!(t.contains(&"Chi phí đang tính".to_string()), "{t:?}");
    assert!(t.iter().any(|s| s.contains("026012")), "{t:?}");
}

#[cfg(unix)]
#[test]
fn usage_an_unreadable_projects_folder_is_an_error_card_not_an_empty_one() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let locked = dir.path().join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    // readable by this user anyway (root)? then there is nothing to check
    let can_read = std::fs::read_dir(&locked).is_ok();
    let d = screen::load(&screen::Source {
        projects: Some(locked.clone()),
        index: None,
        no_index: true,
        include_sandbox: true,
    });
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    if can_read {
        return;
    }
    assert!(
        d.note
            .as_deref()
            .is_some_and(|n| n.contains("Không có quyền đọc")),
        "{:?}",
        d.note
    );
    let t = texts(&drawn_with(d));
    assert!(t.contains(&"Không thể đọc log".to_string()), "{t:?}");
    assert!(!t.contains(&"Dự án trống".to_string()));
}

#[test]
fn usage_the_group_switch_survives_repeated_and_out_of_order_clicks() {
    let mut h = harness(&sample_cfg());
    for (label, header) in [
        ("Agent", "Agent"),
        ("Agent", "Agent"),
        ("Model", "Model"),
        ("Agent", "Agent"),
    ] {
        let list = frame(&mut h);
        click(&mut h, cell_center(&list, label));
        let list = frame(&mut h);
        assert_eq!(first_table_header(&list), header);
        assert_eq!(h.state().state.route, Route::Usage);
        // exactly one cell is highlighted, the one clicked
        let lit: Vec<_> = list
            .iter()
            .filter(|e| e.kind == "tab" && e.text.is_some() && e.fill.is_some())
            .map(|e| e.text.clone().unwrap())
            .collect();
        assert_eq!(lit, vec![label.to_string()]);
    }
    let list = frame(&mut h);
    click(&mut h, cell_center(&list, "Day"));
    let list = frame(&mut h);
    assert_eq!(first_header(&list), "Tokens theo ngày (theo model)");
    // the highlighted cell is the selected one
    let selected = |l: &[Element], label: &str| {
        l.iter()
            .any(|e| e.kind == "tab" && e.text.as_deref() == Some(label) && e.fill.is_some())
    };
    assert!(selected(&list, "Day") && !selected(&list, "Agent"));
}

#[test]
fn usage_a_full_cache_hit_and_a_whole_share_fit_their_boxes() {
    let mut d = sample::usage::data();
    d.cache_hit = Some(1.0);
    d.agents = vec![Row {
        name: "main".into(),
        tokens: 24_600_000,
        cost: Some(38.40),
        estimate: false,
    }];
    let t = texts(&drawn_with(d));
    assert!(t.contains(&"100%".to_string()), "{t:?}");
    assert!(!t.iter().any(|s| s.contains("100.0%")), "{t:?}");
}

// ------------------------------------------------------------------- the refresh thread, the floor

#[test]
fn usage_a_failing_refresh_keeps_the_numbers_and_is_tried_again_a_minute_later() {
    let work = tempfile::tempdir().unwrap();
    copy_dir(&fixture_root(), work.path());
    let cfg = Config {
        projects: Some(work.path().to_path_buf()),
        no_index: true,
        ..Default::default()
    };
    record::begin();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 810.0))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .allow_missing_glyphs()
        .with_step_dt(1.0)
        .with_max_steps(5)
        .with_context_setup(shot::setup)
        .build_ui_state(
            |ui, app: &mut App| {
                record::restart();
                app.draw(ui);
            },
            App::new(&cfg, Route::Usage),
        );
    h.run_steps(2);
    let subtitle = |h: &mut egui_kittest::Harness<'_, App>| {
        record::begin();
        h.run_steps(1);
        // everything the screen says: a small new session changes a number somewhere
        texts(&record::take()).join("|")
    };
    let before = subtitle(&mut h);
    assert!(before.contains("12.7M tokens"), "{before}");
    // the next read panics (on its own thread) ...
    *screen::PANIC_ON.lock().unwrap() = Some(work.path().to_path_buf());
    h.run_steps(61);
    for _ in 0..80 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let _ = subtitle(&mut h);
        if screen::PANIC_ON.lock().unwrap().is_none() {
            break;
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    // ... and the numbers stay (no error card)
    assert_eq!(subtitle(&mut h), before);
    // a transcript appears now: only a second, successful read can show it (busy was cleared)
    let extra = work.path().join("-extra");
    std::fs::create_dir_all(&extra).unwrap();
    let src = fixture_root().join("-fixture-plain");
    for e in std::fs::read_dir(&src).unwrap().flatten() {
        // a new session: its own id, its own message and request ids (the same ids are counted once)
        let sid = e.path().file_stem().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(e.path())
            .unwrap()
            .replace(&sid, "11111111-2222-3333-4444-555555555555")
            .replace("\"msg_", "\"msg_n")
            .replace("\"requestId\":\"", "\"requestId\":\"n");
        std::fs::write(
            extra.join("11111111-2222-3333-4444-555555555555.jsonl"),
            text,
        )
        .unwrap();
    }
    h.run_steps(62);
    let mut after = String::new();
    for _ in 0..80 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        after = subtitle(&mut h);
        if after != before {
            break;
        }
    }
    assert_ne!(after, before, "the next refresh read the new transcript");
}

#[test]
fn usage_a_day_with_a_little_usage_is_taller_than_an_empty_day() {
    let mut d = sample::usage::data();
    d.days[0].tokens = [1_000, 0, 0, 0];
    d.days[1] = day("T4", "2026-12-09", [0; 4]);
    let list = drawn_with(d);
    let h = |date: &str| {
        list.iter()
            .find(|e| e.name.as_deref() == Some(&format!("day-bar {date}")))
            .unwrap()
            .h
    };
    assert!(h("2026-12-08") >= 10.0, "{}", h("2026-12-08"));
    assert!(
        h("2026-12-09") < h("2026-12-08"),
        "an empty day is not taller"
    );
}

#[test]
fn usage_the_sandbox_filter_changes_the_numbers_from_the_index_already_read() {
    // real data: the filter in the app state changes the totals (the loader keeps its index)
    let cfg = Config {
        projects: Some(fixture_root()),
        no_index: true,
        ..Default::default()
    };
    let mut app = App::new(&cfg, Route::Usage);
    app.state.filters.show_sandbox = false;
    record::begin();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 810.0))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .allow_missing_glyphs()
        .with_max_steps(60)
        .with_context_setup(shot::setup)
        .build_ui_state(
            |ui, app: &mut App| {
                record::restart();
                app.draw(ui);
            },
            app,
        );
    let _ = h.run_ok();
    let hidden = texts(&record::take());
    // the transcripts on disk change now: a re-read would show them, the filter alone must not
    // (the cached index is folded again). Nothing is written to the fixtures: the folder is
    // only named; the proof is that the numbers equal those of the index read at the start.
    h.state_mut().state.filters.show_sandbox = true;
    record::begin();
    let _ = h.run_ok();
    let shown = texts(&record::take());
    let want = |include: bool| {
        let d = screen::from_index(&fixture_index(), &screen::now_iso(), include);
        screen::subtitle(&d)
    };
    assert!(hidden.contains(&want(false)), "{hidden:?}");
    assert!(shown.contains(&want(true)), "{shown:?}");
    assert_ne!(want(false), want(true));
}

#[test]
fn usage_the_sandbox_filter_still_works_after_a_failed_refresh() {
    let work = tempfile::tempdir().unwrap();
    copy_dir(&fixture_root(), work.path());
    let cfg = Config {
        projects: Some(work.path().to_path_buf()),
        no_index: true,
        ..Default::default()
    };
    let mut app = App::new(&cfg, Route::Usage);
    app.state.filters.show_sandbox = false;
    record::begin();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 810.0))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .allow_missing_glyphs()
        .with_step_dt(1.0)
        .with_max_steps(5)
        .with_context_setup(shot::setup)
        .build_ui_state(
            |ui, app: &mut App| {
                record::restart();
                app.draw(ui);
            },
            app,
        );
    h.run_steps(2);
    let _ = record::take();
    *screen::PANIC_ON.lock().unwrap() = Some(work.path().to_path_buf());
    h.run_steps(61);
    for _ in 0..80 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        h.run_steps(1);
        if screen::PANIC_ON.lock().unwrap().is_none() {
            break;
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    h.state_mut().state.filters.show_sandbox = true;
    record::begin();
    h.run_steps(3);
    let t = texts(&record::take());
    let want = screen::subtitle(&screen::from_index(
        &{
            let mut i = kit_usage::index::Index {
                version: kit_usage::index::INDEX_VERSION,
                ..Default::default()
            };
            i.refresh(work.path()).unwrap();
            i
        },
        &screen::now_iso(),
        true,
    ));
    assert!(
        t.contains(&want),
        "the filter changes the numbers after a failed refresh: {t:?}"
    );
}

#[test]
fn usage_a_note_that_is_not_about_permission_is_shown_as_it_is() {
    // the sentence tells what to do (update, or use --no-index): no permission advice, no 0
    let note = "Chỉ mục đã lưu do bản kanban-kit mới hơn tạo. Cập nhật kanban-kit, hoặc chạy với --no-index.";
    let d = Data {
        note: Some(note.into()),
        ..Default::default()
    };
    let t = texts(&drawn_with(d));
    assert!(t.contains(&"Không thể đọc log".to_string()), "{t:?}");
    assert!(t.contains(&note.to_string()), "{t:?}");
    assert!(!t.iter().any(|s| s.contains("Cấp quyền")), "{t:?}");
}
