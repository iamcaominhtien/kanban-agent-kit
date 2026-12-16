//! The Insights screen (KAK-36): board strings, visuals, element conformance, every control and
//! the real data against what `kanban-kit usage insights --json` prints. Everything is headless;
//! the only program started besides the headless binary is `kanban-kit` itself, in a sandbox
//! HOME. The real `~/.claude*` is never read or written.

mod common;

use common::*;
use kit_app::design_test;
use kit_app::sample::insights::Ai;
use kit_app::screens::insights;
use kit_app::state::Route;

// ------------------------------------------------------------------------------------- strings

#[test]
fn insights_has_every_board_string() {
    let list = drawn(&sample_cfg(), Route::Insights);
    let missing = missing_strings("Insights", &list);
    assert!(missing.is_empty(), "board strings not drawn: {missing:?}");
}

#[test]
fn insights_dump_text_of_the_binary_has_every_board_string() {
    let o = app(&["--sample", "--screen", "Insights", "--dump-text"]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_lowercase();
    let lines: Vec<&str> = out.lines().collect();
    for s in board_strings("Insights") {
        assert!(lines.contains(&s.to_lowercase().as_str()), "missing {s:?}");
    }
}

// ------------------------------------------------------------------------- visuals and elements

#[test]
fn insights_draws_every_board_visual() {
    design_test::assert_draws_every_visual("Insights");
    let list = drawn(&sample_cfg(), Route::Insights);
    let icon = |n: &str, w: f32| {
        list.iter()
            .any(|e| e.kind == "icon" && e.name.as_deref() == Some(n) && e.w == w)
    };
    // the title sticker, the flower of the mint card and the rail's own icons
    assert!(icon("bulb", 44.0) && icon("flower", 84.0) && icon("bulb", 24.0));
    // the one animation of this board's cards: the growth of the three tracks (nb-grow, 0.8 s)
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("design/source/Insights.dc.html"),
    )
    .expect("board source");
    assert!(src.contains("animation:nb-grow .8s cubic-bezier(.2,.8,.2,1) both"));
    assert_eq!(kit_app::widgets::meter::GROW_SECONDS, 0.8);
    // three tracks, each with its fill, in the board's widths
    let fills: Vec<_> = list
        .iter()
        .filter(|e| e.kind == "box" && e.fill == Some([74, 68, 63]))
        .collect();
    assert_eq!(fills.len(), 3);
    for (f, want) in fills.iter().zip([433.75_f32, 495.72, 539.09]) {
        assert!((f.w - want).abs() < 4.0, "{} vs {want}", f.w);
    }
}

#[test]
fn insights_matches_board_elements() {
    matches_board("Insights", Route::Insights);
}

#[test]
fn insights_draws_six_cards_in_the_boards_grid() {
    let list = drawn(&sample_cfg(), Route::Insights);
    let cards = kit_app::widgets::record::cards(&list);
    assert_eq!(cards.len(), 6);
    let tiles: Vec<(f32, f32)> = cards.iter().map(|c| (c.x.round(), c.y.round())).collect();
    assert_eq!(
        tiles,
        vec![
            (258.0, 211.0),
            (551.0, 211.0),
            (844.0, 211.0),
            (1137.0, 211.0),
            (258.0, 506.0),
            (942.0, 506.0)
        ]
    );
}

// --------------------------------------------------------------------------------- the controls

#[test]
fn insights_each_ai_estimate_badge_opens_the_ai_run_dialog() {
    for i in 0..2 {
        let mut h = harness(&sample_cfg(), Route::Insights);
        let mut badges: Vec<_> = frame(&mut h)
            .into_iter()
            .filter(|e| e.kind == "button" && e.text.as_deref() == Some("✦ AI estimate"))
            .collect();
        badges.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
        assert_eq!(badges.len(), 2);
        click(&mut h, center(&badges[i]));
        assert_eq!(route(&h), Route::AiRun, "badge {i}");
    }
}

#[test]
fn insights_the_search_field_opens_the_palette() {
    let mut h = harness(&sample_cfg(), Route::Insights);
    click(&mut h, egui::pos2(400.0, 63.0));
    assert_eq!(route(&h), Route::Palette);
}

#[test]
fn insights_with_ai_off_says_ai_off_and_shows_no_zero() {
    let mut h = harness(&sample_cfg(), Route::Insights);
    h.state_mut()
        .state
        .data
        .sample
        .as_mut()
        .unwrap()
        .insights
        .ai = Some(Ai::Off);
    let t = texts(&frame(&mut h));
    assert!(t.contains(&"AI off".to_string()), "{t:?}");
    // no AI figure at all: no satisfaction pill, no outcome line, no percent of labelled sessions
    assert!(!t
        .iter()
        .any(|s| s.contains("satisfied") || s.contains("hoàn thành")));
    assert!(!t.iter().any(|s| s.contains("đã gắn nhãn")), "{t:?}");
    assert!(!t.iter().any(|s| s == "0%"), "{t:?}");
}

#[test]
fn insights_without_hand_labels_says_so_and_never_shows_a_zero_agreement() {
    let mut h = harness(&sample_cfg(), Route::Insights);
    {
        let d = &mut h.state_mut().state.data.sample.as_mut().unwrap().insights;
        if let Some(Ai::Labels(l)) = d.ai.as_mut() {
            l.outcome_agree = None;
            l.satisfaction_agree = None;
        }
    }
    let t = texts(&frame(&mut h)).join("\n");
    assert!(t.contains("chưa có nhãn gắn tay"), "{t}");
    assert!(!t.contains("khớp 0%"));
}

#[test]
fn insights_a_rate_that_cannot_be_computed_says_not_recorded_never_zero() {
    let mut h = harness(&sample_cfg(), Route::Insights);
    {
        let d = &mut h.state_mut().state.data.sample.as_mut().unwrap().insights;
        d.automation.value = None;
        d.friction = None;
        d.ended = None;
    }
    let t = texts(&frame(&mut h));
    assert!(
        t.iter().filter(|s| *s == "not recorded").count() >= 3,
        "{t:?}"
    );
    assert!(!t.contains(&"0%".to_string()) && !t.contains(&"0".to_string()));
}

// -------------------------------------------------------------------------------------- real data

fn cli_insights(sb: &Sandbox) -> serde_json::Value {
    let o = std::process::Command::new(real_kit())
        .env("HOME", &sb.home)
        .args([
            "usage",
            "insights",
            "--projects",
            &fixture_abs(),
            "--no-index",
            "--json",
        ])
        .output()
        .expect("the CLI runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&o.stdout).expect("json")
}

#[test]
fn insights_real_data_equals_what_the_cli_prints() {
    let sb = Sandbox::new();
    let cli = cli_insights(&sb);
    let mut h = harness_in(&sb.config(), Route::Insights, Some(sb.home.clone()));
    let t = texts(&frame(&mut h));
    let auto = format!("{:.1}", cli["automation"].as_f64().unwrap());
    let fric = (cli["friction_per_100"].as_f64().unwrap().round() as u32).to_string();
    let rate = (cli["ended_cleanly_rate"].as_f64().unwrap() * 100.0).round() as u32;
    let fin = format!(
        "{} / {} phiên",
        cli["ended_cleanly"], cli["finished_sessions"]
    );
    assert!(t.contains(&auto), "automation {auto} in {t:?}");
    assert!(t.contains(&fric), "friction {fric} in {t:?}");
    assert!(t.contains(&format!("{rate}%")), "ended {rate}% in {t:?}");
    assert!(t.contains(&fin), "{fin} in {t:?}");
    assert!(
        t.iter()
            .any(|s| s.contains(&format!("{} phiên", cli["sessions"]))),
        "sessions in {t:?}"
    );
    // AI is off in a fresh HOME: the screen says so, with no AI figure and no raw error
    assert!(t.contains(&"AI off".to_string()), "{t:?}");
    let all = t.join("\n");
    assert!(!all.contains("$-0.00") && !all.contains("Error") && !all.contains("panicked"));
}

#[test]
fn insights_an_empty_projects_folder_shows_the_state_card() {
    let sb = Sandbox::new();
    let empty = sb.dir.path().join("empty-projects");
    std::fs::create_dir_all(&empty).unwrap();
    let cfg = kit_app::cli::Config {
        projects: Some(empty),
        no_index: true,
        project_dir: Some(sb.project.clone()),
        ..Default::default()
    };
    let mut h = harness_in(&cfg, Route::Insights, Some(sb.home.clone()));
    let t = texts(&frame(&mut h));
    assert!(t.contains(&"Dự án trống".to_string()), "{t:?}");
    assert!(!t.iter().any(|s| s == "0%" || s == "0"));
}

#[test]
fn insights_a_field_missing_in_an_older_transcript_is_not_recorded_not_zero() {
    // `oldver`: no cache split, version 2.0.10; every rate is computed or says it is not recorded
    let sb = Sandbox::new();
    let only = sb.dir.path().join("old-projects");
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(FIXTURE)
        .join("-fixture-oldver");
    std::fs::create_dir_all(only.join("-fixture-oldver")).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        if e.path().is_file() {
            std::fs::copy(e.path(), only.join("-fixture-oldver").join(e.file_name())).unwrap();
        }
    }
    let cfg = kit_app::cli::Config {
        projects: Some(only),
        no_index: true,
        project_dir: Some(sb.project.clone()),
        ..Default::default()
    };
    let mut h = harness_in(&cfg, Route::Insights, Some(sb.home.clone()));
    let t = texts(&frame(&mut h));
    assert!(
        !t.iter().any(|s| s == "0%" || s == "0" || s == "$-0.00"),
        "{t:?}"
    );
    assert!(t.iter().any(|s| s.contains("phiên")), "{t:?}");
}

#[test]
fn insights_friction_level_follows_the_score() {
    assert_eq!(insights::friction_level(18).0, "● Thấp");
    assert_eq!(insights::friction_level(50).0, "● Vừa");
    assert_eq!(insights::friction_level(90).0, "● Cao");
    assert_eq!(insights::friction_score(250.0), 100);
}

#[test]
fn insights_the_agreement_is_computed_per_dimension_and_only_over_sessions_with_both_labels() {
    use kit_usage::ai::{Label, Labels, Outcome, Satisfaction};
    let lab = |s, o| Label {
        satisfaction: s,
        outcome: o,
        model: "haiku".into(),
        labelled_at: "2026-12-16".into(),
    };
    let mut ai = Labels::default();
    let mut hand = Labels::default();
    for (k, a, h) in [
        (
            "a",
            (Satisfaction::Satisfied, Outcome::Completed),
            (Satisfaction::Satisfied, Outcome::Completed),
        ),
        (
            "b",
            (Satisfaction::Angry, Outcome::Completed),
            (Satisfaction::Neutral, Outcome::Completed),
        ),
        (
            "c",
            (Satisfaction::Neutral, Outcome::Partial),
            (Satisfaction::Neutral, Outcome::Abandoned),
        ),
        (
            "d",
            (Satisfaction::Neutral, Outcome::Partial),
            (Satisfaction::Neutral, Outcome::Partial),
        ),
    ] {
        ai.by_session.insert(k.into(), lab(a.0, a.1));
        hand.by_session.insert(k.into(), lab(h.0, h.1));
    }
    // a session with an AI label and no hand label is not compared
    ai.by_session
        .insert("e".into(), lab(Satisfaction::Angry, Outcome::Abandoned));
    let s = insights::labels_summary(&ai, &hand);
    assert_eq!(s.labelled, 5);
    // satisfaction agrees on a, c, d of the four compared; the outcome on a, b, d
    assert_eq!(s.satisfaction_agree, Some((75, 4)));
    assert_eq!(s.outcome_agree, Some((75, 4)));
    let none = insights::labels_summary(&ai, &Labels::default());
    assert_eq!((none.satisfaction_agree, none.outcome_agree), (None, None));
}
