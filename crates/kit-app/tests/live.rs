//! The Live screen (KAK-37): board strings, visuals, element conformance, every control, following
//! by byte offset, the empty and broken states, and idle. Everything is headless: `egui_kittest`
//! harnesses and the binary's `--dump-text` / `--shot`; no window opens. Transcripts are copies of
//! the fixtures in temp folders; nothing reads or writes the real `~/.claude*`.

mod common;

use common::*;
use kit_app::design_test;
use kit_app::screens::live as screen;
use kit_app::screens::sessions;
use kit_app::state::Route;
use kit_app::widgets::record::Element;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const FIXTURE_FILE: &str = "-fixture-plain/ad665187-feec-f587-07cc-351a12cd872e.jsonl";

fn t(list: &[Element]) -> Vec<String> {
    texts(list)
}

/// A projects folder with one fresh copy of a fixture transcript; returns (root, transcript).
fn projects_with_session() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let dst = d.path().join("projects").join(FIXTURE_FILE);
    std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
    std::fs::copy(Path::new(FIXTURE).join(FIXTURE_FILE), &dst).unwrap();
    // a copy may keep the old modification time: a session that is running was written just now
    let f = std::fs::OpenOptions::new().write(true).open(&dst).unwrap();
    f.set_modified(std::time::SystemTime::now()).unwrap();
    (d, dst)
}

fn cfg_for(root: &Path) -> kit_app::cli::Config {
    kit_app::cli::Config {
        projects: Some(root.to_path_buf()),
        no_index: true,
        ..Default::default()
    }
}

/// The app on Live over a copy of the fixture, with its own files under a temp HOME.
fn live_on(d: &tempfile::TempDir) -> H {
    let home = d.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    harness_in(
        &cfg_for(&d.path().join("projects")),
        Route::Live,
        Some(home),
    )
}

/// One assistant line that thinks for 1.5 s (a "thinking" event of the stream).
fn thinking_line(n: u32) -> String {
    format!(
        "{{\"type\":\"assistant\",\"sessionId\":\"ad665187-feec-f587-07cc-351a12cd872e\",\"timestamp\":\"2026-12-14T06:42:{:02}.000Z\",\"thinkingDurationMs\":1500,\"message\":{{\"id\":\"live-{n}\",\"model\":\"claude-opus-4-5\",\"content\":[],\"usage\":{{\"output_tokens\":2}}}}}}\n",
        n % 60
    )
}

fn append(path: &Path, s: &str) {
    let mut f = std::fs::OpenOptions::new().append(true).open(path).unwrap();
    f.write_all(s.as_bytes()).unwrap();
}

/// Run frames until `f` is true (the screen polls on a clock of its own), at most `secs` seconds.
fn wait_for(h: &mut H, secs: u64, mut f: impl FnMut(&mut H) -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        h.run_steps(3);
        if f(h) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

fn thinking_rows(h: &mut H) -> usize {
    t(&frame(h))
        .iter()
        .filter(|s| s.as_str() == "main thinking")
        .count()
}

// ------------------------------------------------------------------------- strings and visuals

#[test]
fn live_has_every_board_string() {
    let list = drawn(&sample_cfg(), Route::Live);
    let missing = missing_strings("Live", &list);
    assert!(missing.is_empty(), "board strings not drawn: {missing:?}");
}

#[test]
fn live_dump_text_of_the_binary_has_every_board_string() {
    let o = app(&["--sample", "--screen", "Live", "--dump-text"]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_lowercase();
    let lines: Vec<&str> = out.lines().collect();
    for s in board_strings("Live") {
        assert!(lines.contains(&s.to_lowercase().as_str()), "missing {s:?}");
    }
}

#[test]
fn live_draws_every_board_visual() {
    design_test::assert_draws_every_visual("Live");
    let list = drawn(&sample_cfg(), Route::Live);
    // the sticker next to the title is 44 px; the five agent icons are 28 px
    assert!(list
        .iter()
        .any(|e| e.kind == "icon" && e.name.as_deref() == Some("action-live") && e.w == 44.0));
    for n in [
        "agent-main",
        "agent-explorer",
        "agent-tester-writer",
        "agent-test-runner",
        "agent-advisor",
    ] {
        assert!(
            list.iter()
                .any(|e| e.kind == "icon" && e.name.as_deref() == Some(n) && e.w == 28.0),
            "{n}"
        );
    }
    assert_eq!(kit_app::widgets::record::cards(&list).len(), 3);
    // the board's motion: nb-fade (the sticker) and nb-pulse (the dots), with its durations
    let src = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("design/source/Live.dc.html"),
    )
    .expect("board source");
    assert!(src.contains("@keyframes nb-fade{0%,100%{opacity:1}50%{opacity:.25}}"));
    assert!(src.contains(".nb-live1{animation:nb-fade 1.6s ease-in-out infinite}"));
    assert!(src.contains(".nb-live2{animation:nb-fade 1.6s ease-in-out .5s infinite}"));
    assert!(src.contains(".pulse{animation:nb-pulse 1.6s ease-in-out infinite}"));
    assert_eq!(screen::FADE_SECONDS, 1.6);
    assert_eq!(screen::FADE_DELAY_SECONDS, 0.5);
    assert_eq!(screen::FADE_LOW_OPACITY, 0.25);
    assert_eq!(kit_app::widgets::tag::PULSE_SECONDS, 1.6);
    // the fade runs 1 -> .25 -> 1 over 1.6 s, the second pair 0.5 s later
    assert!((screen::fade_at(0.0, 0.0) - 1.0).abs() < 1e-4);
    assert!((screen::fade_at(0.8, 0.0) - 0.25).abs() < 1e-4);
    assert!((screen::fade_at(1.6, 0.0) - 1.0).abs() < 1e-4);
    assert!((screen::fade_at(1.3, 0.5) - 0.25).abs() < 1e-4);
    // reduced motion turns the animations off, as the board's media query does
    assert!(src.contains("@media (prefers-reduced-motion:reduce){.fill,.bar,.ringarc,.pulse{animation:none!important}}"));
}

#[test]
fn live_matches_board_elements() {
    matches_board("Live", Route::Live);
}

#[test]
fn live_no_card_is_drawn_for_the_pause_button() {
    let list = drawn(&sample_cfg(), Route::Live);
    assert_eq!(kit_app::widgets::record::cards(&list).len(), 3);
    assert!(t(&list).contains(&"Tạm dừng".to_string()));
}

// ---------------------------------------------------------------------------------- controls

#[test]
fn live_the_search_field_opens_the_palette() {
    let mut h = harness(&sample_cfg(), Route::Live);
    click(&mut h, egui::pos2(400.0, 63.0));
    assert_eq!(route(&h), Route::Palette);
}

#[test]
fn live_clicking_the_session_id_opens_the_session() {
    let mut h = harness(&sample_cfg(), Route::Live);
    let list = frame(&mut h);
    let title = list
        .iter()
        .find(|e| e.text.as_deref() == Some("Phiên đang chạy: 3f9a21"))
        .expect("the banner title")
        .clone();
    // the id is the end of the title
    click(&mut h, egui::pos2(title.x + title.w - 20.0, title.y + 17.0));
    assert_eq!(route(&h), Route::Session);
    assert_eq!(sessions::selected(&h.ctx).as_deref(), Some("3f9a21"));
}

#[test]
fn live_clicking_the_words_before_the_id_does_nothing() {
    let mut h = harness(&sample_cfg(), Route::Live);
    let list = frame(&mut h);
    let title = list
        .iter()
        .find(|e| e.text.as_deref() == Some("Phiên đang chạy: 3f9a21"))
        .unwrap()
        .clone();
    click(&mut h, egui::pos2(title.x + 30.0, title.y + 17.0));
    assert_eq!(route(&h), Route::Live);
}

#[test]
fn live_pause_stops_following_and_resume_shows_what_was_appended() {
    let (d, file) = projects_with_session();
    let mut h = live_on(&d);
    assert!(wait_for(&mut h, 5, |h| screen::status(&h.ctx).is_some()));
    assert_eq!(thinking_rows(&mut h), 0);
    // pause
    let pause = button(&frame(&mut h), "Tạm dừng");
    click(&mut h, center(&pause));
    assert!(screen::paused(&h.ctx));
    assert!(t(&frame(&mut h)).contains(&"Tiếp tục".to_string()));
    append(&file, &thinking_line(1));
    append(&file, &thinking_line(2));
    // 2.5 s later (more than two polls) nothing shows
    let end = Instant::now() + Duration::from_millis(2500);
    while Instant::now() < end {
        h.run_steps(3);
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(
        thinking_rows(&mut h),
        0,
        "paused: appended lines do not appear"
    );
    assert_eq!(
        screen::status(&h.ctx).unwrap().offset,
        std::fs::metadata(&file).unwrap().len()
            - thinking_line(1).len() as u64
            - thinking_line(2).len() as u64
    );
    // resume
    let resume = button(&frame(&mut h), "Tiếp tục");
    click(&mut h, center(&resume));
    assert!(!screen::paused(&h.ctx));
    assert!(
        wait_for(&mut h, 3, |h| thinking_rows(h) == 2),
        "resumed: the two lines appear"
    );
}

// ------------------------------------------------------------------------- real data, following

#[test]
fn live_follows_by_byte_offset_three_appended_lines_show_within_3_seconds() {
    let (d, file) = projects_with_session();
    let mut h = live_on(&d);
    assert!(wait_for(&mut h, 5, |h| screen::status(&h.ctx).is_some()));
    let before = std::fs::metadata(&file).unwrap().len();
    let s0 = screen::status(&h.ctx).unwrap();
    assert_eq!(s0.offset, before, "the first read took the whole file");
    assert_eq!(thinking_rows(&mut h), 0);
    let lines = [thinking_line(1), thinking_line(2), thinking_line(3)];
    let added: u64 = lines.iter().map(|l| l.len() as u64).sum();
    for l in &lines {
        append(&file, l);
    }
    // (a) the three events appear within 3 seconds
    assert!(wait_for(&mut h, 3, |h| thinking_rows(h) == 3));
    // (b) the offset is the file size, (c) the poll read the appended bytes, not the file again
    let s1 = screen::status(&h.ctx).unwrap();
    let size = std::fs::metadata(&file).unwrap().len();
    assert_eq!(size, before + added);
    assert_eq!(s1.offset, size);
    assert_eq!(
        s1.last_bytes, added,
        "read {} bytes, not the whole file",
        s1.last_bytes
    );
    assert!(s1.last_bytes < size);
}

#[test]
fn live_a_half_written_line_waits_and_appears_after_its_newline() {
    let (d, file) = projects_with_session();
    let mut h = live_on(&d);
    assert!(wait_for(&mut h, 5, |h| screen::status(&h.ctx).is_some()));
    let line = thinking_line(7);
    let (head, tail) = line.split_at(40);
    append(&file, head);
    let end = Instant::now() + Duration::from_millis(2500);
    while Instant::now() < end {
        h.run_steps(3);
        std::thread::sleep(Duration::from_millis(100));
    }
    let list = frame(&mut h);
    assert_eq!(thinking_rows(&mut h), 0);
    assert!(
        !t(&list)
            .iter()
            .any(|s| s.contains("panicked") || s.contains("Err(")),
        "nothing wrong is shown"
    );
    assert_eq!(screen::status(&h.ctx).unwrap().notice, None);
    append(&file, tail);
    assert!(wait_for(&mut h, 3, |h| thinking_rows(h) == 1));
}

#[test]
fn live_a_shrunk_file_restarts_from_zero_and_says_restarted() {
    let (d, file) = projects_with_session();
    let mut h = live_on(&d);
    assert!(wait_for(&mut h, 5, |h| screen::status(&h.ctx).is_some()));
    append(&file, &thinking_line(1));
    assert!(wait_for(&mut h, 3, |h| thinking_rows(h) == 1));
    // another, shorter file takes its place
    let other = thinking_line(9);
    std::fs::write(&file, &other).unwrap();
    assert!(wait_for(&mut h, 3, |h| t(&frame(h))
        .iter()
        .any(|s| s.to_lowercase().contains("restarted"))));
    let s = screen::status(&h.ctx).unwrap();
    assert_eq!(s.offset, other.len() as u64);
    assert!(wait_for(&mut h, 3, |h| thinking_rows(h) == 1));
}

#[test]
fn live_a_deleted_file_says_transcript_gone_and_stops_following() {
    let (d, file) = projects_with_session();
    let mut h = live_on(&d);
    assert!(wait_for(&mut h, 5, |h| screen::status(&h.ctx).is_some()));
    std::fs::remove_file(&file).unwrap();
    assert!(wait_for(&mut h, 3, |h| t(&frame(h))
        .iter()
        .any(|s| s.to_lowercase().contains("transcript gone"))));
    assert!(screen::status(&h.ctx).unwrap().gone);
    // while the file is missing it stays stopped
    h.run_steps(5);
    std::thread::sleep(Duration::from_millis(1200));
    h.run_steps(5);
    assert!(screen::status(&h.ctx).is_some_and(|s| s.gone));
}

#[test]
fn live_a_failed_hook_shows_in_coral() {
    let (d, file) = projects_with_session();
    let mut h = live_on(&d);
    assert!(wait_for(&mut h, 5, |h| screen::status(&h.ctx).is_some()));
    append(
        &file,
        "{\"type\":\"system\",\"subtype\":\"stop_hook_summary\",\"timestamp\":\"2026-12-14T06:50:00Z\",\"hookCount\":1,\"hookErrors\":[\"boom\"]}\n",
    );
    assert!(wait_for(&mut h, 3, |h| t(&frame(h))
        .iter()
        .any(|s| s == "main hook failed")));
}

// -------------------------------------------------------------------------------- empty state

#[test]
fn live_with_no_running_session_shows_the_state_card_not_zeros() {
    let empty = tempfile::tempdir().unwrap();
    let list = {
        let mut h = harness(&cfg_for(empty.path()), Route::Live);
        frame(&mut h)
    };
    let s = t(&list);
    assert!(s.contains(&"Chưa có phiên chạy".to_string()), "{s:?}");
    assert!(s.contains(&"Live hiện trống tới khi có Claude Code chạy ở một dự án.".to_string()));
    assert!(!s
        .iter()
        .any(|x| x == "0" || x.contains("$-0.00") || x.contains("Err(")));
}

#[test]
fn live_a_transcript_older_than_two_minutes_is_not_running() {
    let (d, file) = projects_with_session();
    let old = std::time::SystemTime::now() - Duration::from_secs(600);
    let f = std::fs::OpenOptions::new().write(true).open(&file).unwrap();
    f.set_modified(old).unwrap();
    drop(f);
    assert!(screen::newest_running(&d.path().join("projects")).is_none());
    let mut h = live_on(&d);
    h.run_steps(5);
    assert!(t(&frame(&mut h)).contains(&"Chưa có phiên chạy".to_string()));
    assert!(screen::status(&h.ctx).is_none());
}

#[test]
fn live_binary_on_an_empty_folder_exits_0_with_the_state_card() {
    let empty = tempfile::tempdir().unwrap();
    let p = empty.path().to_str().unwrap();
    let o = app(&[
        "--projects",
        p,
        "--no-index",
        "--screen",
        "Live",
        "--dump-text",
    ]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(out.lines().any(|l| l == "Chưa có phiên chạy"), "{out}");
}

#[test]
fn live_binary_on_the_fixture_folder_exits_0_without_an_error_text() {
    let shots = tempfile::tempdir().unwrap();
    let p = fixture_abs();
    let o = app(&[
        "--projects",
        &p,
        "--no-index",
        "--screen",
        "Live",
        "--dump-text",
    ]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(!out.contains("$-0.00") && !out.contains("Err(") && !out.contains("panicked"));
    assert!(!out.contains("Sample data"));
    let o = app(&[
        "--projects",
        &p,
        "--no-index",
        "--screen",
        "Live",
        "--shot",
        shots.path().to_str().unwrap(),
    ]);
    let err = String::from_utf8_lossy(&o.stderr).to_lowercase();
    if o.status.code() != Some(0) && err.contains("adapter") {
        return; // no GPU on this machine: the picture is checked where there is one
    }
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(shots.path().join("Live.png").is_file());
}

#[test]
fn live_real_banner_numbers_equal_the_cli() {
    let (d, _file) = projects_with_session();
    let mut h = live_on(&d);
    assert!(wait_for(&mut h, 5, |h| screen::status(&h.ctx).is_some()));
    let list = frame(&mut h);
    let idx = {
        let mut i = kit_usage::index::Index::default();
        i.refresh(&d.path().join("projects")).unwrap();
        i
    };
    let row = kit_usage::report::sessions(&idx, "2099-01-01T00:00:00Z", 120)
        .into_iter()
        .find(|r| r.session_id.starts_with("ad6651"))
        .expect("the CLI row");
    let want = format!("{} tokens", sessions::fmt_tokens(row.tokens.total()));
    assert!(t(&list).contains(&want), "{want:?} in {:?}", t(&list));
    assert!(t(&list).contains(&"Phiên đang chạy: ad6651".to_string()));
}

// ----------------------------------------------------------------------------------- idle

/// Frames egui would draw in `secs` of an idle screen: one when a repaint was asked for and its
/// delay has run out (the way eframe schedules them), counted from the settled state.
fn idle_frames(h: &mut H, secs: f64) -> usize {
    h.run_steps(3);
    let tick = 1.0 / 60.0;
    let (mut now, mut next, mut frames) = (0.0f64, 0.0f64, 0usize);
    while now < secs {
        now += tick;
        if now >= next {
            h.step();
            frames += 1;
            let delay = h.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            next = if delay == Duration::MAX {
                f64::INFINITY
            } else {
                now + delay.as_secs_f64()
            };
        }
    }
    frames
}

#[test]
fn live_idle_frames_with_the_board_pulse_running_and_with_motion_reduced() {
    // Criterion 11 asks for fewer than 5 frames in 2 idle seconds. The owner decided on
    // 2026-12-16 that the pulse of the dots and the fade of the sticker run for ever, as the board
    // has them, so with motion on that check FAILS by decision (about one frame per 33 ms). What
    // must stay true: with motion reduced, or paused, nothing else repaints.
    let (d, _file) = projects_with_session();
    let mut h = live_on(&d);
    assert!(wait_for(&mut h, 5, |h| screen::status(&h.ctx).is_some()));
    h.run_steps(5);
    let moving = idle_frames(&mut h, 2.0);
    println!("idle frames in 2 s with the pulse running: {moving}");
    assert!(moving >= 5, "the pulse repaints: {moving}");
    h.state_mut().state.settings.reduce_motion = true;
    h.run_steps(5);
    let still = idle_frames(&mut h, 2.0);
    println!("idle frames in 2 s with motion reduced: {still}");
    assert!(still < 5, "{still} frames");
}

#[test]
fn live_a_paused_screen_asks_for_no_repaint_at_all() {
    let (d, _file) = projects_with_session();
    let mut h = live_on(&d);
    assert!(wait_for(&mut h, 5, |h| screen::status(&h.ctx).is_some()));
    screen::set_paused(&h.ctx, true);
    h.run_steps(5);
    assert!(idle_frames(&mut h, 2.0) <= 1);
}

#[test]
fn live_a_session_without_usage_says_not_recorded_never_zero() {
    let d = tempfile::tempdir().unwrap();
    let dst = d.path().join("projects/-p/a.jsonl");
    std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
    std::fs::copy(
        Path::new(FIXTURE).join("-fixture-running/026012f4-a58a-bb25-6a03-1b1a74a031ed.jsonl"),
        &dst,
    )
    .unwrap();
    let f = std::fs::OpenOptions::new().write(true).open(&dst).unwrap();
    f.set_modified(std::time::SystemTime::now()).unwrap();
    drop(f);
    let mut h = live_on(&d);
    assert!(wait_for(&mut h, 5, |h| screen::status(&h.ctx).is_some()));
    let s = t(&frame(&mut h));
    assert!(s.contains(&"tokens: chưa ghi".to_string()), "{s:?}");
    assert!(
        !s.iter()
            .any(|x| x == "0 tokens" || x == "0" || x.contains("$-0.00")),
        "{s:?}"
    );
}

#[test]
fn live_switches_to_a_newer_running_session_in_another_project() {
    let (d, _a) = projects_with_session();
    let mut h = live_on(&d);
    assert!(wait_for(&mut h, 5, |h| screen::status(&h.ctx).is_some()));
    let b = d
        .path()
        .join("projects/-other/bbbbbb11-0000-0000-0000-000000000000.jsonl");
    std::fs::create_dir_all(b.parent().unwrap()).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    std::fs::write(&b, thinking_line(1)).unwrap();
    assert!(wait_for(&mut h, 6, |h| screen::status(&h.ctx)
        .is_some_and(|s| s.path == b)));
}

#[test]
fn live_a_file_written_again_at_the_same_path_after_gone_is_followed_again() {
    let (d, file) = projects_with_session();
    let mut h = live_on(&d);
    assert!(wait_for(&mut h, 5, |h| screen::status(&h.ctx).is_some()));
    std::fs::remove_file(&file).unwrap();
    assert!(wait_for(&mut h, 4, |h| screen::status(&h.ctx)
        .is_some_and(|s| s.gone)));
    std::fs::write(&file, thinking_line(1)).unwrap();
    assert!(wait_for(&mut h, 6, |h| screen::status(&h.ctx)
        .is_some_and(|s| !s.gone)));
}

#[test]
fn live_a_forked_session_is_named_by_its_file_and_its_own_lines_count() {
    // the fork copies its parent's records (session id 1f808ba2...): the file names the session
    let d = tempfile::tempdir().unwrap();
    let name = "9e0d09ab-2d35-b38d-e0b6-012f09208565";
    let dst = d.path().join(format!("projects/-f/{name}.jsonl"));
    std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
    std::fs::copy(
        Path::new(FIXTURE).join(format!("-fixture-fork/{name}.jsonl")),
        &dst,
    )
    .unwrap();
    let f = std::fs::OpenOptions::new().write(true).open(&dst).unwrap();
    f.set_modified(std::time::SystemTime::now()).unwrap();
    drop(f);
    let mut h = live_on(&d);
    assert!(wait_for(&mut h, 5, |h| screen::status(&h.ctx).is_some()));
    let s = t(&frame(&mut h));
    assert!(s.contains(&"Phiên đang chạy: 9e0d09".to_string()), "{s:?}");
    append(
        &dst,
        &thinking_line(5).replace("ad665187-feec-f587-07cc-351a12cd872e", name),
    );
    assert!(
        wait_for(&mut h, 3, |h| thinking_rows(h) == 1),
        "the fork's own line shows"
    );
}

#[test]
fn live_a_file_with_more_events_than_the_transcript_keeps_shows_none_as_news() {
    let (d, file) = projects_with_session();
    let mut big = String::new();
    for n in 0..450u32 {
        big.push_str(&thinking_line(n));
    }
    append(&file, &big);
    let mut h = live_on(&d);
    assert!(wait_for(&mut h, 5, |h| screen::status(&h.ctx).is_some()));
    assert_eq!(
        thinking_rows(&mut h),
        0,
        "the oldest 400 are not recent events"
    );
}
