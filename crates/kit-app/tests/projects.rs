//! The Projects screen (KAK-31): its strings, its controls, its edge cases and its real data. Every
//! check is headless (`egui_kittest`, or the binary with `--dump-text` / `--shot`): nothing opens a
//! window, and nothing reads or writes the real `~/.claude*` (the data tests read folders of
//! fixtures, the binary runs with a HOME of its own).

use egui::{vec2, Pos2, Rect};
use egui_kittest::Harness;
use kit_app::app::App;
use kit_app::cli::Config;
use kit_app::sample::projects::{Data, Project, Worktree};
use kit_app::screens::projects::{self, Action};
use kit_app::state::Route;
use kit_app::widgets::record::{self, Element};
use kit_usage::index::Index;
use kit_usage::report;
use std::path::{Path, PathBuf};

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    manifest().join("../kit-usage/tests/fixtures/home/.claude/projects")
}

fn shapes() -> PathBuf {
    manifest().join("../kit-usage/tests/fixtures/shapes/.claude/projects")
}

fn harness(cfg: Config, route: Route) -> Harness<'static, App> {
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
            App::new(&cfg, route),
        );
    h.run_steps(60);
    h
}

fn sample_harness() -> Harness<'static, App> {
    harness(
        Config {
            sample: true,
            ..Default::default()
        },
        Route::Projects,
    )
}

/// What the last frame drew.
fn drawn() -> Vec<Element> {
    let list = record::take();
    record::begin();
    list
}

fn texts(list: &[Element]) -> Vec<String> {
    list.iter().filter_map(|e| e.text.clone()).collect()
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

// the centres of the controls on the board (1440 x 810)
const SEARCH: Pos2 = Pos2::new(468.0, 63.0);
const CARDS: [(&str, Pos2); 6] = [
    ("kanban-agent-kit", Pos2::new(543.0, 350.0)),
    ("api-gateway", Pos2::new(982.0, 350.0)),
    ("ml-notebooks", Pos2::new(1275.0, 350.0)),
    ("docs-site", Pos2::new(445.0, 645.0)),
    ("infra-terraform", Pos2::new(836.0, 645.0)),
    (
        "enterprise-analytics-data-pipeline-orchestration-and-reporting-service-for-the-finance-team",
        Pos2::new(1227.0, 645.0),
    ),
];

/// Run the binary headless in a HOME of its own. It refuses an argument list without a headless
/// flag: a test must never open a window on the machine of whoever runs it.
fn run(home: &Path, args: &[&std::ffi::OsStr]) -> std::process::Output {
    assert!(
        args.iter().any(|a| *a == "--dump-text" || *a == "--shot"),
        "refusing to start the app without --dump-text or --shot (it would open a window): {args:?}"
    );
    std::process::Command::new(env!("CARGO_BIN_EXE_kanban-kit-app"))
        .env("HOME", home)
        .env("USERPROFILE", home)
        .args(args)
        .output()
        .expect("the binary runs")
}

fn os(s: &str) -> &std::ffi::OsStr {
    std::ffi::OsStr::new(s)
}

fn no_gpu(o: &std::process::Output) -> bool {
    o.status.code() != Some(0)
        && String::from_utf8_lossy(&o.stderr)
            .to_lowercase()
            .contains("adapter")
}

fn board_strings() -> Vec<String> {
    let text = std::fs::read_to_string(manifest().join("design/strings/Projects.json"))
        .expect("the board's strings file");
    serde_json::from_str(&text).expect("a JSON list of strings")
}

// ------------------------------------------------------------------------------ strings

#[test]
fn projects_has_every_board_string() {
    // the drawing itself (what the elements say) ...
    let h = sample_harness();
    drop(h);
    let drawn = kit_app::shot::draw(
        &Config {
            sample: true,
            ..Default::default()
        },
        Route::Projects,
        false,
    )
    .unwrap();
    let have: Vec<String> = record::texts(&drawn.elements)
        .iter()
        .map(|t| t.to_lowercase())
        .collect();
    let missing: Vec<String> = board_strings()
        .into_iter()
        .filter(|s| !have.contains(&s.to_lowercase()))
        .collect();
    assert!(missing.is_empty(), "board strings not drawn: {missing:?}");
    // ... and what the binary prints
    let home = tempfile::tempdir().unwrap();
    let o = run(
        home.path(),
        &[
            os("--sample"),
            os("--screen"),
            os("Projects"),
            os("--dump-text"),
        ],
    );
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_lowercase();
    let lines: Vec<&str> = out.lines().collect();
    let missing: Vec<String> = board_strings()
        .into_iter()
        .filter(|s| !lines.contains(&s.to_lowercase().as_str()))
        .collect();
    assert!(missing.is_empty(), "missing from --dump-text: {missing:?}");
}

// ------------------------------------------------------------------------------ controls

fn open_card(i: usize) {
    let (name, pos) = CARDS[i];
    let mut h = sample_harness();
    assert_eq!(h.state().state.route, Route::Projects, "before the click");
    click(&mut h, pos);
    assert_eq!(h.state().state.route, Route::Sessions, "after the click");
    assert_eq!(h.state().state.filters.project.as_deref(), Some(name));
}

#[test]
fn projects_card_1_opens_sessions_filtered_to_its_project() {
    open_card(0);
}

#[test]
fn projects_card_2_opens_sessions_filtered_to_its_project() {
    open_card(1);
}

#[test]
fn projects_card_3_opens_sessions_filtered_to_its_project() {
    open_card(2);
}

#[test]
fn projects_card_4_opens_sessions_filtered_to_its_project() {
    open_card(3);
}

#[test]
fn projects_card_5_opens_sessions_filtered_to_its_project() {
    open_card(4);
}

#[test]
fn projects_card_6_opens_sessions_filtered_to_its_project() {
    open_card(5);
}

#[test]
fn projects_sessions_shows_a_chip_with_the_project_name() {
    for (name, pos) in [CARDS[0], CARDS[3]] {
        let mut h = sample_harness();
        click(&mut h, pos);
        h.run_steps(3);
        let t = texts(&drawn());
        let chip = format!("Dự án: {name} ✕");
        assert!(t.contains(&chip), "no chip `{chip}` on Sessions: {t:?}");
    }
}

#[test]
fn projects_search_field_opens_the_palette() {
    let mut h = sample_harness();
    click(&mut h, SEARCH);
    assert_eq!(h.state().state.route, Route::Palette);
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
fn projects_card_shadow_is_4_at_rest_5_on_hover_and_0_pressed() {
    for (i, (_, pos)) in CARDS.iter().enumerate() {
        let id = format!("project-{i}");
        let mut h = sample_harness();
        h.run_steps(10);
        assert_eq!(lift(&id), 4.0, "{id} at rest");
        h.event(egui::Event::PointerMoved(*pos));
        h.run_steps(20);
        assert_eq!(lift(&id), 5.0, "{id} hovered");
        h.event(egui::Event::PointerButton {
            pos: *pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        });
        h.run_steps(20);
        assert_eq!(lift(&id), 0.0, "{id} pressed");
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
        assert_eq!(h.state().state.route, Route::Projects, "{id}: no click");
        assert_eq!(lift(&id), 4.0, "{id} after the pointer left");
    }
}

#[test]
fn projects_reduced_motion_lifts_at_once() {
    let mut h = sample_harness();
    h.state_mut().state.settings.reduce_motion = true;
    h.event(egui::Event::PointerMoved(CARDS[1].1));
    h.run_steps(1);
    assert_eq!(lift("project-1"), 5.0);
}

// ------------------------------------------------------------------------------ edge cases

/// Draw `data` on the screen and return what was drawn.
fn draw_data(data: &Data) -> Vec<Element> {
    record::begin();
    let mut h = Harness::builder()
        .with_size(vec2(1440.0, 810.0))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .allow_missing_glyphs()
        .with_max_steps(200)
        .with_context_setup(kit_app::shot::setup)
        .build_ui(|ui| {
            record::restart();
            let content = Rect::from_min_max(egui::pos2(234.0, 94.0), egui::pos2(1438.0, 808.0));
            projects::draw(ui, data, content);
        });
    h.run_ok();
    drop(h);
    drawn()
}

fn cards(list: &[Element]) -> Vec<&Element> {
    record::cards(list)
}

#[test]
fn projects_a_very_long_name_is_cut_with_an_ellipsis_and_the_full_name_shows_on_hover() {
    let mut h = sample_harness();
    h.run_steps(10);
    let list = drawn();
    let long = CARDS[5].0;
    // the card keeps the board's size
    let card = cards(&list)[5];
    assert!((card.w - 374.67).abs() < 0.1, "{card:?}");
    // the name is recorded in full (the board's text), in a box that ends inside the card
    let name = list
        .iter()
        .find(|e| e.kind == "text" && e.text.as_deref() == Some(long))
        .expect("the full name is recorded");
    assert!(name.x + name.w <= card.x + card.w - 20.0, "{name:?}");
    // hovering the card shows the full name
    h.event(egui::Event::PointerMoved(CARDS[5].1));
    h.run_steps(5);
    let list = drawn();
    assert!(
        list.iter()
            .any(|e| e.kind == "tooltip" && e.text.as_deref() == Some(long)),
        "no tooltip with the full name"
    );
    // a short name needs no tooltip
    h.event(egui::Event::PointerMoved(CARDS[3].1));
    h.run_steps(5);
    assert!(!drawn().iter().any(|e| e.kind == "tooltip"));
}

#[test]
fn projects_a_deleted_worktree_is_still_listed_and_marked() {
    let mut p = Project::new("repo", 3_000_000, 1.5, 4);
    p.worktrees = vec![
        Worktree::new("main"),
        Worktree {
            name: "gone".into(),
            deleted: true,
        },
    ];
    let list = draw_data(&Data {
        projects: vec![p],
        ..Default::default()
    });
    let t = texts(&list);
    assert!(t.contains(&"gone · đã xóa".to_string()), "{t:?}");
    assert!(t.contains(&"main".to_string()), "{t:?}");
    assert!(t.contains(&"2 worktrees".to_string()), "{t:?}");
}

#[test]
fn projects_one_project_is_one_card_of_the_boards_width() {
    let plain = draw_data(&Data {
        projects: vec![Project::new("solo", 1_000_000, 1.0, 2)],
        ..Default::default()
    });
    let c = cards(&plain);
    assert_eq!(c.len(), 1);
    // a card of the 3-a-row grid (4 of 12 columns), not stretched over the row
    assert!(
        (c[0].w - 374.67).abs() < 0.1 && (c[0].x - 258.0).abs() < 0.1,
        "{c:?}"
    );
    let mut wt = Project::new("solo", 1_000_000, 1.0, 2);
    wt.worktrees = vec![Worktree::new("main"), Worktree::new("w")];
    let wide = draw_data(&Data {
        projects: vec![wt],
        ..Default::default()
    });
    let c = cards(&wide);
    assert_eq!(c.len(), 1);
    assert!(
        (c[0].w - 570.0).abs() < 0.1,
        "the board's first card: {c:?}"
    );
}

#[test]
fn projects_more_than_six_projects_scroll_instead_of_shrinking() {
    let projects: Vec<Project> = (0..9)
        .map(|i| Project::new(&format!("p{i}"), 1_000_000 - i * 1000, 1.0, 1))
        .collect();
    let list = draw_data(&Data {
        projects,
        ..Default::default()
    });
    let c = cards(&list);
    assert_eq!(c.len(), 9);
    assert!(c.iter().all(|c| (c.h - 278.5).abs() < 0.1));
    // the third row starts below the two rows of the board
    assert!((c[6].y - (211.0 + 2.0 * 294.5)).abs() < 0.1, "{:?}", c[6]);
}

#[test]
fn projects_an_unknown_figure_is_a_word_not_a_zero() {
    let mut running = Project::new("busy", 0, 0.0, 1);
    running.cost = None;
    running.running = 1;
    let mut quiet = Project::new("quiet", 0, 0.0, 1);
    quiet.cost = None;
    let list = draw_data(&Data {
        projects: vec![running, quiet],
        ..Default::default()
    });
    let t = texts(&list);
    assert!(t.contains(&"đang tính".to_string()), "{t:?}");
    assert!(t.contains(&"not recorded".to_string()), "{t:?}");
    assert!(t.contains(&"not priced".to_string()), "{t:?}");
    assert!(
        !t.iter()
            .any(|s| s == "0" || s == "0.0M" || s == "$0.00" || s.contains("$-0")),
        "{t:?}"
    );
}

#[test]
fn projects_an_estimated_cost_carries_the_est_mark() {
    let mut p = Project::new("p", 2_000_000, 1.384, 1);
    p.estimated = true;
    let t = texts(&draw_data(&Data {
        projects: vec![p],
        ..Default::default()
    }));
    assert!(t.contains(&"$1.38 est.".to_string()), "{t:?}");
}

#[test]
fn projects_a_sandbox_project_is_marked() {
    let mut p = Project::new("scratch", 1_000_000, 1.0, 1);
    p.sandbox = true;
    let t = texts(&draw_data(&Data {
        projects: vec![p],
        ..Default::default()
    }));
    assert!(t.contains(&"sandbox".to_string()), "{t:?}");
}

#[test]
fn projects_many_worktrees_stay_in_one_row_inside_the_card() {
    let mut p = Project::new("repo", 5_000_000, 5.0, 30);
    p.worktrees = std::iter::once("main".to_string())
        .chain((0..12).map(|i| format!("worktree-number-{i}")))
        .map(|n| Worktree::new(&n))
        .collect();
    let list = draw_data(&Data {
        projects: vec![p],
        ..Default::default()
    });
    let card = cards(&list)[0].clone();
    let chips: Vec<&Element> = list.iter().filter(|e| e.kind == "chip").collect();
    assert!(chips.len() >= 2);
    assert!(
        chips.iter().all(|c| c.x + c.w <= card.x + card.w - 20.0),
        "a chip leaves the card: {chips:?}"
    );
    let more = chips.last().unwrap().text.clone().unwrap();
    assert!(more.starts_with('+'), "the rest is `+N`: {more}");
    assert!(texts(&list).contains(&"13 worktrees".to_string()));
}

#[test]
fn projects_the_sandbox_filter_hiding_every_session_shows_the_filter_card() {
    let data = Data {
        projects: vec![],
        hidden_sessions: 3,
        note: None,
    };
    let list = draw_data(&data);
    let t = texts(&list);
    assert!(t.contains(&"Không khớp bộ lọc".to_string()), "{t:?}");
    assert!(t.contains(&"Xóa bộ lọc để xem lại".to_string()), "{t:?}");
    assert_eq!(cards(&list).len(), 1);
    // the button shows the sandbox projects
    record::begin();
    let mut h = Harness::builder()
        .with_size(vec2(1440.0, 810.0))
        .with_pixels_per_point(1.0)
        .allow_missing_glyphs()
        .with_context_setup(kit_app::shot::setup)
        .build_ui_state(
            |ui, a: &mut Action| {
                record::restart();
                let content =
                    Rect::from_min_max(egui::pos2(234.0, 94.0), egui::pos2(1438.0, 808.0));
                let r = projects::draw(ui, &data, content);
                if r != Action::None {
                    *a = r;
                }
            },
            Action::None,
        );
    h.run();
    let btn = drawn()
        .iter()
        .find(|e| e.text.as_deref() == Some("Xóa bộ lọc để xem lại"))
        .map(|e| Rect::from_min_size(egui::pos2(e.x, e.y), vec2(e.w, e.h)).center())
        .expect("the button is drawn");
    h.event(egui::Event::PointerMoved(btn));
    h.run();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: btn,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        });
        h.run();
    }
    assert_eq!(*h.state(), Action::ShowSandbox);
}

#[test]
fn projects_no_session_at_all_shows_the_empty_project_card() {
    let t = texts(&draw_data(&Data::default()));
    assert!(t.contains(&"Dự án trống".to_string()), "{t:?}");
    assert!(
        !t.iter().any(|s| s.contains("phiên") && s.starts_with('0')),
        "no zero counts: {t:?}"
    );
}

#[test]
fn projects_an_unreadable_folder_says_so_in_words() {
    let t = texts(&draw_data(&Data {
        note: Some("Không có quyền đọc thư mục phiên.".into()),
        ..Default::default()
    }));
    assert!(t.contains(&"Không đọc được dữ liệu".to_string()), "{t:?}");
    assert!(t.contains(&"Không có quyền đọc thư mục phiên.".to_string()));
}

// ------------------------------------------------------------------------------ real data

fn index_of(root: &Path) -> Index {
    let mut idx = Index {
        version: kit_usage::index::INDEX_VERSION,
        ..Default::default()
    };
    idx.refresh(root).expect("the fixtures are read");
    idx
}

const NOW: &str = "2027-06-01T00:00:00Z";

/// The card's name for a key of the report: the last folder of a repository path, or the
/// transcripts folder's name (without its leading `-`) for a session that recorded no `cwd`.
fn last_folder(key: &str) -> String {
    match key.strip_prefix('-') {
        Some(dir) if !key.contains('/') => dir.to_string(),
        _ => key.rsplit('/').next().unwrap().to_string(),
    }
}

#[test]
fn projects_real_data_equals_the_report_by_project_of_the_same_fixture() {
    let idx = index_of(&fixtures());
    for sandbox in [false, true] {
        let d = projects::real::from_index(&idx, NOW, sandbox);
        // the functions `kanban-kit usage report --by project` calls
        let t = report::totals_at(&idx, sandbox, NOW, 120);
        let c = report::cost_totals(&idx, NOW, 120, sandbox);
        // the groups of the report: those with tokens and those that only have a cost
        let keys: std::collections::BTreeSet<&String> =
            t.by_project.keys().chain(c.by_project.keys()).collect();
        for key in &keys {
            let p = d
                .projects
                .iter()
                .find(|p| p.name == last_folder(key))
                .unwrap_or_else(|| panic!("no card for {key}"));
            assert_eq!(
                p.tokens,
                t.by_project.get(*key).map_or(0, |m| m.total()),
                "{key}"
            );
            assert_eq!(
                p.cost,
                c.by_project.get(*key).and_then(|g| g.cost_usd),
                "{key}"
            );
        }
        // the report leaves a running session out; its project still has a card that says so
        let extra: Vec<&Project> = d
            .projects
            .iter()
            .filter(|p| !keys.iter().any(|k| last_folder(k) == p.name))
            .collect();
        assert!(
            extra
                .iter()
                .all(|p| p.running > 0 && p.tokens == 0 && p.cost.is_none()),
            "{extra:?}"
        );
        assert_eq!(d.projects.len(), keys.len() + extra.len());
        let rows = report::sessions(&idx, NOW, 120)
            .into_iter()
            .filter(|r| sandbox || !r.sandbox)
            .count();
        assert_eq!(d.total_sessions(), rows, "sessions, sandbox={sandbox}");
    }
}

#[test]
fn projects_sandbox_only_projects_are_hidden_by_default_and_marked_when_shown() {
    let idx = index_of(&fixtures());
    let hidden = projects::real::from_index(&idx, NOW, false);
    assert!(hidden.projects.iter().all(|p| !p.sandbox));
    assert!(hidden.hidden_sessions >= 1);
    assert!(!hidden.projects.iter().any(|p| p.name == "fixture-sandbox"));
    let shown = projects::real::from_index(&idx, NOW, true);
    let p = shown
        .projects
        .iter()
        .find(|p| p.sandbox)
        .expect("the sandbox project is listed");
    assert_eq!(p.name, "fixture-sandbox");
    assert_eq!(shown.hidden_sessions, 0);
    assert_eq!(shown.projects.len(), hidden.projects.len() + 1);
}

#[test]
fn projects_sessions_in_worktrees_of_one_repository_are_one_card() {
    let idx = index_of(&shapes());
    let d = projects::real::from_index(&idx, NOW, true);
    let repo: Vec<&Project> = d.projects.iter().filter(|p| p.name == "repo").collect();
    assert_eq!(
        repo.len(),
        1,
        "one card for the repository: {:?}",
        d.projects
    );
    let p = repo[0];
    assert_eq!(p.sessions, 3);
    let names: Vec<&str> = p.worktrees.iter().map(|w| w.name.as_str()).collect();
    assert_eq!(names, ["main", "w1", "w2"]);
    // no folder of that name exists here: history is kept and marked
    assert!(p.worktrees.iter().all(|w| w.deleted));
    // the card's tokens are the sum of the three sessions, as the CLI report groups them
    let t = report::totals_at(&idx, true, NOW, 120);
    assert_eq!(p.tokens, t.by_project["/shape/repo"].total());
}

#[test]
fn projects_a_worktree_folder_that_exists_is_not_marked_deleted() {
    // the same sessions, with the repository really on disk
    let root = tempfile::tempdir().unwrap();
    let repo = root.path().join("repo");
    std::fs::create_dir_all(repo.join(".claude/worktrees/w1")).unwrap();
    // forward slashes: a Windows path would need escaping inside the JSON line
    let repo_s = repo.to_str().unwrap().replace('\\', "/");
    let projects_dir = root.path().join("projects");
    for (dir, cwd) in [
        ("-a", repo_s.clone()),
        ("-b", format!("{}/.claude/worktrees/w1", repo_s)),
        ("-c", format!("{}/.claude/worktrees/w2", repo_s)),
    ] {
        std::fs::create_dir_all(projects_dir.join(dir)).unwrap();
        let line = format!(
            r#"{{"type":"user","timestamp":"2026-10-04T08:45:40.422Z","version":"2.1.286","uuid":"u-{dir}","sessionId":"s-{dir}","cwd":"{cwd}","message":{{"role":"user","content":"x"}}}}
{{"type":"assistant","timestamp":"2026-10-04T08:45:41.422Z","version":"2.1.286","uuid":"a-{dir}","sessionId":"s-{dir}","cwd":"{cwd}","message":{{"role":"assistant","model":"claude-sonnet-4-5","usage":{{"input_tokens":10,"output_tokens":20}},"content":[]}}}}
"#
        );
        std::fs::write(projects_dir.join(dir).join(format!("s-{dir}.jsonl")), line).unwrap();
    }
    let idx = index_of(&projects_dir);
    // a temp folder counts as a sandbox: show them
    let d = projects::real::from_index(&idx, NOW, true);
    assert_eq!(d.projects.len(), 1, "{:?}", d.projects);
    let w = &d.projects[0].worktrees;
    let state: Vec<(&str, bool)> = w.iter().map(|w| (w.name.as_str(), w.deleted)).collect();
    assert_eq!(
        state,
        [("main", false), ("w1", false), ("w2", true)],
        "only the folder that is gone is marked"
    );
}

#[test]
fn projects_sessions_filter_accepts_a_worktree_session_under_its_repository_name() {
    use kit_app::screens::sessions::project_name;
    assert_eq!(project_name(Some("/shape/repo"), "-x"), "repo");
    assert_eq!(
        project_name(Some("/shape/repo/.claude/worktrees/w1"), "-y"),
        "repo"
    );
    assert_eq!(project_name(None, "-fixture-foo"), "fixture-foo");
}

fn shot_args<'a>(projects: &'a Path, dir: &'a Path, extra: &[&'a str]) -> Vec<&'a std::ffi::OsStr> {
    let mut a = vec![
        os("--projects"),
        projects.as_os_str(),
        os("--no-index"),
        os("--screen"),
        os("Projects"),
    ];
    a.extend(extra.iter().map(|s| os(s)));
    a.push(os("--shot"));
    a.push(dir.as_os_str());
    a
}

#[test]
fn projects_on_the_fixture_folder_draws_without_an_error() {
    let home = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let p = fixtures();
    let o = run(home.path(), &shot_args(&p, out.path(), &[]));
    if no_gpu(&o) {
        return;
    }
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(out.path().join("Projects.png").is_file());
    let elements = std::fs::read_to_string(out.path().join("Projects.elements.json")).unwrap();
    assert!(
        !elements.contains("$-0.00")
            && !elements.contains("Err(")
            && !elements.contains("panicked")
            && !elements.contains("Sample data"),
        "{elements}"
    );
    // dump-text of the same folder
    let o = run(
        home.path(),
        &[
            os("--projects"),
            p.as_os_str(),
            os("--no-index"),
            os("--screen"),
            os("Projects"),
            os("--dump-text"),
        ],
    );
    assert_eq!(o.status.code(), Some(0));
    let t = String::from_utf8_lossy(&o.stdout);
    for name in ["plain", "subagents"] {
        assert!(t.lines().any(|l| l == name), "{name} missing: {t}");
    }
}

#[test]
fn projects_on_an_empty_folder_shows_the_empty_project_card() {
    let home = tempfile::tempdir().unwrap();
    let empty = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let o = run(home.path(), &shot_args(empty.path(), out.path(), &[]));
    if no_gpu(&o) {
        return;
    }
    assert_eq!(o.status.code(), Some(0));
    assert!(out.path().join("Projects.png").is_file());
    let o = run(
        home.path(),
        &[
            os("--projects"),
            empty.path().as_os_str(),
            os("--no-index"),
            os("--screen"),
            os("Projects"),
            os("--dump-text"),
        ],
    );
    assert_eq!(o.status.code(), Some(0));
    let t = String::from_utf8_lossy(&o.stdout);
    let lines: Vec<&str> = t.lines().collect();
    assert!(lines.contains(&"Dự án trống"), "{lines:?}");
    assert!(
        !lines.iter().any(|l| l.starts_with("0 ") || *l == "$0.00"),
        "no zeros: {lines:?}"
    );
}

#[test]
fn projects_the_binary_with_a_missing_folder_exits_0_with_a_card() {
    let home = tempfile::tempdir().unwrap();
    let missing = home.path().join("nope");
    let o = run(
        home.path(),
        &[
            os("--projects"),
            missing.as_os_str(),
            os("--no-index"),
            os("--screen"),
            os("Projects"),
            os("--dump-text"),
        ],
    );
    assert_eq!(o.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&o.stdout).contains("Dự án trống"));
}

// ------------------------------------------------------------------------------ review findings

/// A transcript of one session in `cwd` with one assistant turn of `model` at `ts`.
fn write_session(root: &Path, dir: &str, cwd: &str, model: &str, ts: &str) {
    std::fs::create_dir_all(root.join(dir)).unwrap();
    let line = format!(
        r#"{{"type":"user","timestamp":"{ts}","version":"2.1.286","uuid":"u-{dir}","sessionId":"s-{dir}","cwd":"{cwd}","message":{{"role":"user","content":"x"}}}}
{{"type":"assistant","timestamp":"{ts}","version":"2.1.286","uuid":"a-{dir}","sessionId":"s-{dir}","cwd":"{cwd}","message":{{"role":"assistant","model":"{model}","usage":{{"input_tokens":1000,"output_tokens":2000}},"content":[]}}}}
"#
    );
    std::fs::write(root.join(dir).join(format!("s-{dir}.jsonl")), line).unwrap();
}

#[test]
fn projects_two_repositories_with_one_folder_name_are_told_apart_by_their_folder() {
    let root = tempfile::tempdir().unwrap();
    write_session(
        root.path(),
        "-a",
        "/w1/app",
        "claude-sonnet-4-5",
        "2026-10-04T08:45:40.000Z",
    );
    write_session(
        root.path(),
        "-b",
        "/w2/app",
        "claude-sonnet-4-5",
        "2026-10-04T08:45:41.000Z",
    );
    let d = projects::real::from_index(&index_of(root.path()), NOW, true);
    assert_eq!(d.projects.len(), 2);
    let keys: Vec<&str> = d.projects.iter().map(|p| p.key.as_str()).collect();
    assert!(
        keys.contains(&"/w1/app") && keys.contains(&"/w2/app"),
        "{keys:?}"
    );
    // a click on one of them filters by its folder, not by the shared name
    let list_action = std::cell::RefCell::new(Action::None);
    let mut h = Harness::builder()
        .with_size(vec2(1440.0, 810.0))
        .with_pixels_per_point(1.0)
        .allow_missing_glyphs()
        .with_context_setup(kit_app::shot::setup)
        .build_ui(|ui| {
            let content = Rect::from_min_max(egui::pos2(234.0, 94.0), egui::pos2(1438.0, 808.0));
            let r = projects::draw(ui, &d, content);
            if r != Action::None {
                *list_action.borrow_mut() = r;
            }
        });
    h.run();
    let at = egui::pos2(445.0, 350.0);
    h.event(egui::Event::PointerMoved(at));
    h.run();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        });
        h.run();
    }
    let got = list_action.borrow().clone();
    assert!(
        matches!(&got, Action::Open(k) if k.starts_with("/w") && k.ends_with("/app")),
        "{got:?}"
    );
    // Sessions keeps only the sessions of that repository
    let mut st = kit_app::state::State::new(
        Route::Sessions,
        kit_app::state::Data::default(),
        PathBuf::from("."),
    );
    let Action::Open(k) = got else { unreachable!() };
    st.filters.project = Some(k.clone());
    st.filters.sessions_chips = vec![true, false, false];
    let row = |repo: &str| kit_app::screens::sessions::Row {
        project: "app".into(),
        repo: repo.into(),
        ..Default::default()
    };
    assert!(kit_app::screens::sessions::passes(&st, &row(&k)));
    // the row that Sessions builds from the same transcripts carries the same key
    let idx2 = index_of(root.path());
    let now_rows = report::sessions(&idx2, NOW, 120);
    let built: Vec<String> = now_rows
        .iter()
        .map(|r| kit_app::screens::sessions::row_from(r, false, None, 0).repo)
        .collect();
    assert!(built.contains(&k), "{built:?} lacks {k}");
    let other = if k == "/w1/app" { "/w2/app" } else { "/w1/app" };
    assert!(!kit_app::screens::sessions::passes(&st, &row(other)));
}

#[test]
fn projects_a_cost_with_unpriced_sessions_says_so() {
    let root = tempfile::tempdir().unwrap();
    write_session(
        root.path(),
        "-a",
        "/w/mix",
        "claude-sonnet-4-5",
        "2026-10-04T08:45:40.000Z",
    );
    write_session(
        root.path(),
        "-b",
        "/w/mix",
        "mystery-model-x",
        "2026-10-04T09:45:40.000Z",
    );
    let d = projects::real::from_index(&index_of(root.path()), NOW, true);
    let p = &d.projects[0];
    assert_eq!(p.unpriced, 1, "{p:?}");
    let t = texts(&draw_data(&d));
    assert!(t.iter().any(|s| s.ends_with("+ 1 chưa có giá")), "{t:?}");
    assert_eq!(
        kit_app::screens::sessions::short_project("/Users/x/work/app"),
        "…/work/app"
    );
    assert_eq!(kit_app::screens::sessions::short_project("app"), "app");
    assert_eq!(
        kit_app::screens::sessions::short_project("/workspace"),
        "/workspace"
    );
    assert_eq!(kit_app::screens::sessions::short_project("/"), "/");
}

#[test]
fn projects_finished_unpriced_work_is_not_called_calculating_because_one_session_runs() {
    let root = tempfile::tempdir().unwrap();
    write_session(
        root.path(),
        "-a",
        "/w/busy",
        "mystery-model-x",
        "2026-10-04T08:45:40.000Z",
    );
    // within two minutes of NOW: running
    write_session(
        root.path(),
        "-b",
        "/w/busy",
        "claude-sonnet-4-5",
        "2027-05-31T23:59:30.000Z",
    );
    let d = projects::real::from_index(&index_of(root.path()), NOW, true);
    let p = &d.projects[0];
    assert_eq!((p.sessions, p.running), (2, 1), "{p:?}");
    let t = texts(&draw_data(&d));
    assert!(t.contains(&"not priced".to_string()), "{t:?}");
}

#[test]
fn projects_a_worktree_called_main_does_not_hide_the_repository_main() {
    let root = tempfile::tempdir().unwrap();
    write_session(
        root.path(),
        "-a",
        "/w/r",
        "claude-sonnet-4-5",
        "2026-10-04T08:45:40.000Z",
    );
    write_session(
        root.path(),
        "-b",
        "/w/r/.claude/worktrees/main",
        "claude-sonnet-4-5",
        "2026-10-04T08:45:41.000Z",
    );
    let d = projects::real::from_index(&index_of(root.path()), NOW, true);
    let names: Vec<&str> = d.projects[0]
        .worktrees
        .iter()
        .map(|w| w.name.as_str())
        .collect();
    assert_eq!(names, ["main", "worktrees/main"], "{names:?}");
}

#[test]
fn projects_a_folder_on_an_unmounted_volume_is_not_marked_deleted() {
    let root = tempfile::tempdir().unwrap();
    write_session(
        root.path(),
        "-a",
        "/Volumes/NoSuchDisk-kak31/r/.claude/worktrees/w",
        "claude-sonnet-4-5",
        "2026-10-04T08:45:40.000Z",
    );
    let d = projects::real::from_index(&index_of(root.path()), NOW, true);
    assert!(
        d.projects[0].worktrees.iter().all(|w| !w.deleted),
        "{:?}",
        d.projects[0]
    );
}

#[test]
fn projects_the_share_bar_is_a_whole_per_cent_like_the_board() {
    // 1.6M of 24.6M is 6.5 %: the board draws 7 %
    let list = draw_data(&Data {
        projects: vec![
            Project::new("a", 1_600_000, 1.0, 1),
            Project::new("b", 23_000_000, 1.0, 1),
        ],
        ..Default::default()
    });
    let share: Vec<&Element> = list
        .iter()
        .filter(|e| e.name.as_deref() == Some("share"))
        .collect();
    let track = 374.67 - 44.0 - 4.0;
    assert!((share[0].w - 0.07 * track).abs() < 0.3, "{}", share[0].w);
}

#[test]
fn projects_the_filter_card_draws_the_filter_sticker() {
    let list = draw_data(&Data {
        hidden_sessions: 2,
        ..Default::default()
    });
    assert!(list
        .iter()
        .any(|e| e.kind == "icon" && e.name.as_deref() == Some("action-filter")));
}

#[test]
fn projects_a_long_project_name_does_not_stretch_the_sessions_chip() {
    let mut h = sample_harness();
    click(&mut h, CARDS[5].1);
    h.run_steps(3);
    let list = drawn();
    let chip = list
        .iter()
        .find(|e| e.text.as_deref().is_some_and(|t| t.starts_with("Dự án: ")))
        .expect("the chip");
    assert!(chip.w < 400.0, "{chip:?}");
}

#[test]
fn projects_an_estimated_cost_with_unpriced_sessions_keeps_est() {
    let mut p = Project::new("p", 2_000_000, 1.2, 2);
    p.estimated = true;
    p.unpriced = 1;
    let t = texts(&draw_data(&Data {
        projects: vec![p],
        ..Default::default()
    }));
    assert!(
        t.contains(&"$1.20 est. + 1 chưa có giá".to_string()),
        "{t:?}"
    );
}
