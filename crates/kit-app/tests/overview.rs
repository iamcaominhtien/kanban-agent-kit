//! The Overview screen (KAK-30): its strings, its controls, its edge cases and its real data. Every
//! check is headless (`egui_kittest`, or the binary with `--dump-text`): nothing opens a window,
//! and nothing reads or writes the real `~/.claude*` (the data tests read a folder of fixtures,
//! the binary runs with a HOME of its own).

use egui::{vec2, Pos2, Rect};
use egui_kittest::Harness;
use kit_app::app::App;
use kit_app::cli::Config;
use kit_app::sample::overview::{Agent, Context, Cost, Data, Day, Status, Unused};
use kit_app::screens::overview::{self, Sources};
use kit_app::state::Route;
use kit_app::widgets::record::{self, Element};
use std::path::{Path, PathBuf};

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    manifest().join("../kit-usage/tests/fixtures/home/.claude/projects")
}

fn harness(cfg: Config) -> Harness<'static, App> {
    record::begin();
    let mut h = Harness::builder()
        .with_size(vec2(1440.0, 810.0))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .allow_missing_glyphs()
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(200)
        .with_context_setup(kit_app::shot::setup)
        .build_ui_state(
            |ui, app: &mut App| {
                record::restart();
                app.draw(ui);
            },
            App::new(&cfg, Route::Overview),
        );
    // the flame never stops moving: a fixed number of frames, not "until nothing changes"
    h.run_steps(30);
    h
}

fn sample_harness() -> Harness<'static, App> {
    harness(Config {
        sample: true,
        ..Default::default()
    })
}

/// What the last frame drew.
fn drawn() -> Vec<Element> {
    let list = record::take();
    record::begin();
    list
}

fn click(h: &mut Harness<'_, App>, pos: Pos2) {
    h.event(egui::Event::PointerMoved(pos));
    h.run_steps(3);
    let ev = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    h.event(ev(true));
    h.run_steps(3);
    h.event(ev(false));
    h.run_steps(3);
}

/// Click `pos` and require the route to change from Overview to `to` (a real pointer click).
fn click_goes_to(pos: Pos2, to: Route) {
    let mut h = sample_harness();
    assert_eq!(h.state().state.route, Route::Overview, "before the click");
    click(&mut h, pos);
    assert_eq!(h.state().state.route, to, "after clicking {pos:?}");
}

// the centres of the controls on the board (1440 x 810)
const SEARCH: Pos2 = Pos2::new(468.0, 63.0);
const TOKENS: Pos2 = Pos2::new(543.0, 357.0);
const TICKET: Pos2 = Pos2::new(982.0, 357.0);
const CACHE: Pos2 = Pos2::new(1275.0, 357.0);
const AGENTS: Pos2 = Pos2::new(543.0, 650.0);
const CONTEXT: Pos2 = Pos2::new(1129.0, 580.0);
const BULB: Pos2 = Pos2::new(1129.0, 722.0);

/// Run the binary headless in a HOME of its own. It refuses an argument list without `--dump-text`:
/// a test must never open a window on the machine of whoever runs it.
fn run_dump_text(home: &Path, args: &[&std::ffi::OsStr]) -> std::process::Output {
    assert!(
        args.iter().any(|a| *a == "--dump-text"),
        "refusing to start the app without --dump-text (it would open a window): {args:?}"
    );
    std::process::Command::new(env!("CARGO_BIN_EXE_kanban-kit-app"))
        .env("HOME", home)
        .env("USERPROFILE", home)
        .args(args)
        .output()
        .expect("the binary runs")
}

fn strings_of_the_board() -> Vec<String> {
    let text = std::fs::read_to_string(manifest().join("design/strings/Overview.json"))
        .expect("the board's strings file");
    serde_json::from_str(&text).expect("a JSON list of strings")
}

#[test]
fn overview_has_every_board_string() {
    let _h = sample_harness();
    let drawn_text: Vec<String> = record::texts(&drawn())
        .iter()
        .map(|t| t.to_lowercase())
        .collect();
    let board = strings_of_the_board();
    assert!(board.len() > 40);
    let missing: Vec<_> = board
        .iter()
        .filter(|s| !drawn_text.contains(&s.to_lowercase()))
        .collect();
    assert!(missing.is_empty(), "board strings not drawn: {missing:?}");
}

#[test]
fn overview_dump_text_of_the_binary_has_every_board_string() {
    let home = std::env::temp_dir().join(format!("kit-app-overview-home-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let out = run_dump_text(
        &home,
        &["--sample", "--screen", "Overview", "--dump-text"].map(std::ffi::OsStr::new),
    );
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).expect("UTF-8");
    let lines: Vec<String> = text.lines().map(str::to_lowercase).collect();
    for s in strings_of_the_board() {
        assert!(
            lines.contains(&s.to_lowercase()),
            "{s:?} is not in --dump-text"
        );
    }
    for must in [
        "24.6M tokens",
        "$38.40",
        "89%",
        "7 NGÀY",
        "27.9k",
        "Vượt 2.9k",
        "9 mục đã tải, chưa dùng",
    ] {
        assert!(
            text.lines().any(|l| l == must),
            "{must:?} is not in --dump-text"
        );
    }
}

// ---- controls: one test each ----

#[test]
fn overview_search_field_opens_the_palette() {
    click_goes_to(SEARCH, Route::Palette);
}

#[test]
fn overview_command_k_opens_the_palette() {
    let mut h = sample_harness();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    h.run_steps(3);
    assert_eq!(h.state().state.route, Route::Palette);
}

#[test]
fn overview_tokens_card_goes_to_usage() {
    click_goes_to(TOKENS, Route::Usage);
}

#[test]
fn overview_cache_card_goes_to_usage() {
    click_goes_to(CACHE, Route::Usage);
}

#[test]
fn overview_agents_card_goes_to_session() {
    click_goes_to(AGENTS, Route::Session);
}

#[test]
fn overview_start_context_card_goes_to_context() {
    click_goes_to(CONTEXT, Route::Context);
}

#[test]
fn overview_bulb_card_goes_to_loaded() {
    click_goes_to(BULB, Route::Loaded);
}

#[test]
fn overview_ticket_card_is_not_a_link() {
    click_goes_to(TICKET, Route::Overview);
}

/// The shadow offset the card of `id` reports in the last frame.
fn lift(id: &str) -> f32 {
    let list = drawn();
    list.iter()
        .find(|e| e.kind == "lift" && e.name.as_deref() == Some(id))
        .unwrap_or_else(|| panic!("no lift record for {id}"))
        .shadow
}

#[test]
fn overview_card_shadow_is_4_at_rest_5_on_hover_and_0_pressed() {
    for (id, pos) in [
        ("tokens", TOKENS),
        ("cache", CACHE),
        ("agents", AGENTS),
        ("context", CONTEXT),
        ("bulb", BULB),
    ] {
        let mut h = sample_harness();
        h.run_steps(10);
        assert_eq!(lift(id), 4.0, "{id} at rest");
        h.event(egui::Event::PointerMoved(pos));
        h.run_steps(20);
        assert_eq!(lift(id), 5.0, "{id} hovered");
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        });
        h.run_steps(20);
        assert_eq!(lift(id), 0.0, "{id} pressed");
        // leave the card with the button still down, then let go: no click, the card is at rest
        let away = egui::pos2(5.0, 805.0);
        h.event(egui::Event::PointerMoved(away));
        h.event(egui::Event::PointerButton {
            pos: away,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        });
        h.run_steps(20);
        assert_eq!(h.state().state.route, Route::Overview, "{id}: no click");
        assert_eq!(lift(id), 4.0, "{id} after the pointer left");
    }
}

#[test]
fn overview_reduced_motion_lifts_at_once() {
    let mut h = sample_harness();
    h.state_mut().state.settings.reduce_motion = true;
    h.event(egui::Event::PointerMoved(TOKENS));
    h.run_steps(1);
    assert_eq!(lift("tokens"), 5.0);
}

// ---- edge cases, drawn through the same code path as the sample ----

fn draw_data(data: &Data) -> Vec<Element> {
    record::begin();
    let d = data.clone();
    let mut h = Harness::builder()
        .with_size(vec2(1440.0, 810.0))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .allow_missing_glyphs()
        .with_max_steps(200)
        .with_context_setup(kit_app::shot::setup)
        .build_ui(move |ui| {
            record::restart();
            let content = Rect::from_min_max(egui::pos2(234.0, 94.0), egui::pos2(1438.0, 808.0));
            overview::draw(ui, &d, content);
        });
    h.run_steps(60);
    drop(h);
    drawn()
}

fn texts(list: &[Element]) -> Vec<String> {
    record::texts(list)
}

fn days(tokens: [u64; 7]) -> Vec<Day> {
    ["T2", "T3", "T4", "T5", "T6", "T7", "CN"]
        .iter()
        .zip(tokens)
        .map(|(l, t)| Day {
            label: (*l).into(),
            tokens: t,
        })
        .collect()
}

fn base() -> Data {
    kit_app::sample::overview::sample()
}

#[test]
fn overview_sample_and_edge_data_use_the_same_drawing() {
    let sample = draw_data(&base());
    assert_eq!(record::cards(&sample).len(), 6);
    let edge = draw_data(&Data {
        streak: None,
        ..base()
    });
    assert_eq!(record::cards(&edge).len(), 6);
}

#[test]
fn overview_no_sessions_shows_one_empty_card_and_no_bars() {
    let list = draw_data(&Data {
        empty: true,
        ..Default::default()
    });
    assert_eq!(record::cards(&list).len(), 1, "one card");
    let t = texts(&list);
    for want in ["Dự án trống", "Chưa có dữ liệu"] {
        assert!(t.contains(&want.to_string()), "{want} in {t:?}");
    }
    assert!(
        t.iter().any(|s| s.starts_with("Chưa có phiên nào.")),
        "what to do next: {t:?}"
    );
    assert!(
        !list.iter().any(|e| e.kind == "shape" && e.radius == 8.0),
        "no bars"
    );
    assert!(
        !t.iter().any(|s| s.trim() == "0" || s.contains("$0")),
        "no zeros: {t:?}"
    );
}

#[test]
fn overview_a_day_without_sessions_keeps_its_label_and_has_no_bar() {
    let list = draw_data(&Data {
        days: days([0, 1_000_000, 0, 2_000_000, 0, 0, 6_300_000]),
        ..base()
    });
    let t = texts(&list);
    for l in ["T2", "T3", "T4", "T5", "T6", "T7", "CN"] {
        assert!(t.contains(&l.to_string()), "{l}");
    }
    let bars = list
        .iter()
        .filter(|e| e.kind == "shape" && e.radius == 8.0 && e.shadow == 2.0)
        .count();
    assert_eq!(bars, 3, "only the days with tokens draw a bar");
}

#[test]
fn overview_bars_stay_inside_the_plot_and_the_tallest_is_80_percent() {
    let list = draw_data(&base());
    let bars: Vec<_> = list
        .iter()
        .filter(|e| e.kind == "shape" && e.radius == 8.0 && e.shadow == 2.0)
        .collect();
    assert_eq!(bars.len(), 7);
    let tallest = bars.iter().map(|b| b.h).fold(0.0, f32::max);
    // the board's plot is 157.74 px high, the tallest bar 126.19
    assert!((tallest - 126.19).abs() < 1.0, "tallest {tallest}");
    for b in &bars {
        assert!(b.y >= 299.0 - 0.5, "bar above the plot: {b:?}");
    }
}

#[test]
fn overview_running_session_shows_the_note_and_pending_cost_says_dang_tinh() {
    let t = texts(&draw_data(&Data {
        running_note: true,
        cost: Some(Cost::Pending),
        ..base()
    }));
    assert!(t.contains(&"chưa gồm phiên đang chạy".to_string()));
    assert!(t.contains(&"đang tính".to_string()));
    assert!(!t.iter().any(|s| s.contains("$0")), "{t:?}");
    let none = texts(&draw_data(&Data {
        running_note: false,
        ..base()
    }));
    assert!(!none.contains(&"chưa gồm phiên đang chạy".to_string()));
}

#[test]
fn overview_estimated_cost_carries_the_est_mark() {
    let t = texts(&draw_data(&Data {
        cost: Some(Cost::Usd {
            usd: 0.21,
            estimated: true,
        }),
        ..base()
    }));
    assert!(t.contains(&"$0.21 est.".to_string()), "{t:?}");
}

#[test]
fn overview_unknown_streak_is_not_a_bare_zero() {
    let t = texts(&draw_data(&Data {
        streak: None,
        ..base()
    }));
    assert!(t.contains(&"Không có dữ liệu".to_string()), "{t:?}");
    assert!(!t.iter().any(|s| s.contains("0 NGÀY")), "{t:?}");
}

#[test]
fn overview_start_context_over_exactly_at_and_under_the_limit() {
    let pill = |tokens: u64| -> Vec<String> {
        texts(&draw_data(&Data {
            context: Some(Context {
                tokens,
                limit: 25_000,
            }),
            ..base()
        }))
    };
    let over = pill(27_900);
    assert!(over.contains(&"Vượt 2.9k".to_string()), "{over:?}");
    for at in [25_000, 24_999] {
        let t = pill(at);
        assert!(t.contains(&"Dưới giới hạn".to_string()), "{at}: {t:?}");
        assert!(!t.iter().any(|s| s.starts_with("Vượt")), "{at}: {t:?}");
    }
    assert!(pill(25_001).contains(&"Vượt 1".to_string()));
    // the limit mark is on the track: the word under it is the limit
    assert!(over.contains(&"25k".to_string()));
}

#[test]
fn overview_unknown_start_context_and_unused_are_words_not_zeros() {
    let t = texts(&draw_data(&Data {
        context: None,
        unused: None,
        cache_hit: None,
        ..base()
    }));
    assert!(
        t.iter().filter(|s| *s == "not recorded").count() >= 2,
        "{t:?}"
    );
    assert!(!t.iter().any(|s| s.trim() == "0" || s.contains("$-0")));
}

#[test]
fn overview_a_week_of_unpriced_models_says_not_priced_not_calculating() {
    let t = texts(&draw_data(&Data {
        cost: Some(Cost::Unpriced),
        ..base()
    }));
    assert!(t.contains(&"not priced".to_string()), "{t:?}");
    assert!(!t.iter().any(|s| s.contains("$-0")));
}

#[test]
fn overview_unused_with_nothing_to_save_hides_the_saving_pill() {
    let t = texts(&draw_data(&Data {
        unused: Some(Unused {
            count: 0,
            tokens: 0,
        }),
        ..base()
    }));
    assert!(!t.iter().any(|s| s.starts_with("Tiết kiệm")), "{t:?}");
}

#[test]
fn overview_many_and_long_agent_names_stay_inside_the_card() {
    let agents: Vec<Agent> = (0..9)
        .map(|i| Agent {
            icon: "agent-main".into(),
            name: format!("a-very-long-agent-type-name-number-{i}"),
            status: Status::Done,
        })
        .collect();
    let list = draw_data(&Data { agents, ..base() });
    let card = record::cards(&list)
        .into_iter()
        .find(|c| c.x == 258.0 && c.y > 500.0)
        .expect("the agents card")
        .clone();
    let names: Vec<_> = list
        .iter()
        .filter(|e| e.kind == "text" && e.text.as_deref().is_some_and(|t| t.starts_with("a-very")))
        .collect();
    assert_eq!(names.len(), 5, "at most five rows");
    for n in names {
        assert!(n.x + n.w <= card.x + card.w, "{n:?} leaves the card");
    }
}

#[test]
fn overview_subtitle_names_the_week_across_months_and_years() {
    let mut d = base();
    d.first_day = (28, 12);
    d.last_day = (3, 1);
    assert_eq!(
        overview::subtitle(&d),
        "Tuần này, 28 thg 12 đến 3 thg 1 · 6 dự án · 112 phiên"
    );
    assert_eq!(
        overview::subtitle(&base()),
        "Tuần này, 8 đến 14 thg 12 · 6 dự án · 112 phiên"
    );
}

#[test]
fn overview_token_numbers_are_formatted_at_their_boundaries() {
    for (n, s) in [
        (0, "0"),
        (999, "999"),
        (999_949, "999.9k"),
        (999_950, "1M"),
        (999_960_000, "1B"),
        (1_000, "1k"),
        (1_050, "1.1k"),
        (24_600_000, "24.6M"),
        (25_000, "25k"),
        (27_900, "27.9k"),
        (1_000_000, "1M"),
        (1_234_567_890, "1.2B"),
    ] {
        assert_eq!(overview::fmt_tokens(n), s, "{n}");
    }
}

#[test]
fn overview_animations_are_eased_and_staggered_like_the_board() {
    // nb-up .7s per bar, 0.05 s apart; nb-ringdraw 1s after 1.1s; nb-grow .8s
    assert!(overview::anim_t(0.0, 0.0, overview::BAR_UP_SECONDS) < 1e-6);
    let t = overview::anim_t(0.175, 0.0, overview::BAR_UP_SECONDS);
    assert!((t - 0.767).abs() < 0.01, "{t}");
    assert!(overview::anim_t(0.1, 0.3, overview::BAR_UP_SECONDS) < 1e-6);
    assert!(overview::anim_t(5.0, 0.3, overview::BAR_UP_SECONDS) > 0.999);
    assert!(overview::anim_t(1.0, overview::RING_DRAW_DELAY_SECONDS, 1.0) < 1e-6);
    assert!(overview::anim_t(2.2, overview::RING_DRAW_DELAY_SECONDS, 1.0) > 0.999);
    assert_eq!(overview::BAR_STAGGER_SECONDS, 0.05);
    assert_eq!(overview::FLAME_DELAY_SECONDS, 2.3);
}

// ---- real data: the fixtures, against what the CLI reports ----

fn sources(projects: &Path, include_sandbox: bool) -> Sources {
    Sources {
        projects: projects.to_path_buf(),
        index: None,
        limit_file: None,
        items: None,
        include_sandbox,
        project: None,
        // the day after the newest fixture session
        now: kit_core::timeutil::parse_iso("2026-12-14T12:00:00Z").unwrap(),
    }
}

#[test]
fn overview_real_data_equals_the_report_of_the_same_fixture() {
    let d = overview::load_from(&sources(&fixtures(), false));
    assert!(!d.empty);
    // `usage report --by day`: 2026-12-13 has 429438 tokens and the cost of its session
    assert_eq!(d.total_tokens, 429_438);
    assert_eq!(d.days.len(), 7);
    assert_eq!(d.days.iter().map(|x| x.tokens).sum::<u64>(), 429_438);
    // the week of the board: Tuesday 8 to Monday 14 December; the 13th is the Sunday
    let labels: Vec<_> = d.days.iter().map(|x| x.label.as_str()).collect();
    assert_eq!(labels, ["T3", "T4", "T5", "T6", "T7", "CN", "T2"]);
    assert_eq!(d.days[5].tokens, 429_438);
    assert_eq!((d.first_day, d.last_day), ((8, 12), (14, 12)));
    match d.cost {
        Some(Cost::Usd { usd, estimated }) => {
            assert!((usd - 0.21).abs() < 0.005, "{usd}");
            assert!(
                estimated,
                "the session has no cost-state: its cost is estimated"
            );
        }
        other => panic!("cost {other:?}"),
    }
    // "now" is the 14th and the last session day the 13th: the streak runs up to yesterday
    assert_eq!(d.streak, Some(1));
    assert!(!d.latest_week);
    // sandbox sessions are left out unless Settings shows them
    let with = overview::load_from(&sources(&fixtures(), true));
    assert_eq!(with.total_tokens, 429_438 + 308_439);
}

#[test]
fn overview_the_week_ends_today_and_an_old_machine_shows_its_latest_week_and_says_so() {
    // today is the 14th: the week is 8 to 14, so the 13th is inside it and the 14th is empty
    let d = overview::load_from(&sources(&fixtures(), false));
    assert_eq!((d.first_day, d.last_day), ((8, 12), (14, 12)));
    assert_eq!(d.days.last().unwrap().tokens, 0, "today has no usage yet");
    // three months later nothing falls in the week: the latest week with usage is shown
    let mut src = sources(&fixtures(), false);
    src.now = kit_core::timeutil::parse_iso("2027-03-15T12:00:00Z").unwrap();
    let old = overview::load_from(&src);
    assert!(old.latest_week);
    assert_eq!((old.first_day, old.last_day), ((7, 12), (13, 12)));
    assert_eq!(old.total_tokens, 429_438);
    assert_eq!(
        old.streak, None,
        "a streak that ended long ago is not shown"
    );
    assert!(overview::subtitle(&old).starts_with("Tuần gần nhất, 7 đến 13 thg 12"));
}

#[test]
fn overview_real_data_is_drawn_without_zeros_or_error_text() {
    let d = overview::load_from(&sources(&fixtures(), false));
    let t = texts(&draw_data(&d));
    assert!(t.contains(&"429.4k tokens".to_string()), "{t:?}");
    assert!(t.contains(&"$0.21 est.".to_string()), "{t:?}");
    assert!(!t
        .iter()
        .any(|s| s.contains("$-0") || s.to_lowercase().contains("error")));
    assert!(!t.iter().any(|s| s.trim() == "0"));
}

#[test]
fn overview_an_empty_or_missing_folder_gives_the_empty_state() {
    let dir = tempfile::tempdir().unwrap();
    let d = overview::load_from(&sources(dir.path(), false));
    assert!(d.empty);
    let missing = dir.path().join("nope");
    assert!(overview::load_from(&sources(&missing, false)).empty);
    // a file instead of a folder is not an error either
    let f = dir.path().join("afile");
    std::fs::write(&f, "x").unwrap();
    assert!(overview::load_from(&sources(&f, false)).empty);
}

#[test]
fn overview_a_running_session_is_noted_and_left_out_of_the_total() {
    // the fixture's running session wrote its last record at this time; ten seconds later it runs
    let mut src = sources(&fixtures(), false);
    let idx = {
        let mut i = kit_usage::index::Index {
            version: kit_usage::index::INDEX_VERSION,
            ..Default::default()
        };
        i.refresh(&src.projects).unwrap();
        i
    };
    let last = idx
        .files
        .values()
        .filter(|e| !e.agg.is_subagent && e.agg.cost.is_none() && e.agg.had_assistant)
        .filter_map(|e| e.agg.last_ts.clone())
        .max()
        .expect("sessions");
    let running = idx
        .files
        .values()
        .filter(|e| !e.agg.is_subagent && e.agg.last_ts.is_some())
        .map(|e| e.agg.last_ts.clone().unwrap())
        .max()
        .unwrap();
    let _ = last;
    src.now = kit_core::timeutil::parse_iso(&running).unwrap() + 10;
    let d = overview::load_from(&src);
    assert!(d.running_note, "a session was written 10 s ago");
    // the week still ends today; the running session's tokens are in no bar and no total
    assert_eq!(d.days.len(), 7);
    assert_eq!(d.total_tokens, 0);
    let t = texts(&draw_data(&d));
    assert!(t.contains(&"đang tính".to_string()), "{t:?}");
    assert!(
        !t.iter().any(|s| s.trim() == "0" || s.contains("$0")),
        "{t:?}"
    );
}

#[test]
fn overview_the_real_binary_draws_fixtures_and_an_empty_folder() {
    // `--dump-text` is headless; HOME is a temp folder, so the real ~/.claude* is not read
    let home = std::env::temp_dir().join(format!("kit-app-overview-real-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let empty = tempfile::tempdir().unwrap();
    let run = |projects: &Path| {
        let out = run_dump_text(
            &home,
            &[
                std::ffi::OsStr::new("--projects"),
                projects.as_os_str(),
                std::ffi::OsStr::new("--no-index"),
                std::ffi::OsStr::new("--screen"),
                std::ffi::OsStr::new("Overview"),
                std::ffi::OsStr::new("--dump-text"),
            ],
        );
        assert_eq!(out.status.code(), Some(0));
        String::from_utf8(out.stdout).unwrap()
    };
    let fixture = run(&fixtures());
    assert!(fixture.lines().any(|l| l == "429.4k tokens"), "{fixture}");
    let none = run(empty.path());
    assert!(none.lines().any(|l| l == "Dự án trống"), "{none}");
    assert!(none.lines().any(|l| l == "Chưa có dữ liệu"), "{none}");
    assert!(!none.lines().any(|l| l.trim() == "0"), "{none}");
    // nothing was written under the fake HOME's .claude
    assert!(!home.join(".claude").exists());
}

#[test]
fn overview_a_transcript_without_readable_records_is_the_empty_state_not_nonsense() {
    let dir = tempfile::tempdir().unwrap();
    let sub = dir.path().join("-x");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("a.jsonl"), b"not json\n\0\n").unwrap();
    let d = overview::load_from(&sources(dir.path(), false));
    assert!(d.empty, "{d:?}");
}

#[test]
fn overview_a_running_session_today_counts_for_the_streak() {
    let mut src = sources(&fixtures(), false);
    let idx = {
        let mut i = kit_usage::index::Index {
            version: kit_usage::index::INDEX_VERSION,
            ..Default::default()
        };
        i.refresh(&src.projects).unwrap();
        i
    };
    let newest = idx
        .files
        .values()
        .filter(|e| !e.agg.is_subagent)
        .filter_map(|e| e.agg.last_ts.clone())
        .max()
        .unwrap();
    src.now = kit_core::timeutil::parse_iso(&newest).unwrap() + 10;
    let d = overview::load_from(&src);
    assert!(d.running_note);
    assert!(
        d.streak.is_some_and(|n| n >= 1),
        "a running session is today's activity: {:?}",
        d.streak
    );
}

#[test]
fn overview_a_long_agent_name_ends_in_an_ellipsis_before_the_status_pill() {
    let agents = vec![Agent {
        icon: "agent-main".into(),
        name: "x".repeat(160),
        status: Status::Running,
    }];
    let list = draw_data(&Data { agents, ..base() });
    let name = list
        .iter()
        .find(|e| e.kind == "text" && e.text.as_deref().is_some_and(|t| t.starts_with("xxx")))
        .expect("the name");
    assert!(name.text.as_deref().unwrap().ends_with('…'));
    let pill = list
        .iter()
        .find(|e| e.kind == "pill" && e.text.as_deref() == Some("Đang chạy"))
        .unwrap();
    assert!(name.x + name.w <= pill.x, "{name:?} reaches {pill:?}");
}

#[test]
fn overview_tab_gives_the_tiles_a_focus_ring_path() {
    // keyboard: Tab reaches a tile and Enter opens it
    let mut h = sample_harness();
    for _ in 0..12 {
        h.key_press(egui::Key::Tab);
        h.run_steps(2);
    }
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_ne!(
        h.state().state.route,
        Route::Overview,
        "Tab then Enter opened something"
    );
}
