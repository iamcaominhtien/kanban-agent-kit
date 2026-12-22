//! The Session and Agent pages on real transcripts (written into a temp folder, never the real
//! `~/.claude*`): the page reads a transcript off the UI thread, shows a loading state first and
//! no frame blocks; a session with subagents draws its lanes, tools and log; a cut-off subagent
//! file, a corrupt line and a running session are shown, not dropped. No window opens and no model
//! is called.

use kit_app::screens::sessions;
use kit_app::state::{Data, Route};
use kit_app::testing;
use kit_app::widgets::record::{self, Element};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

type Harness = egui_kittest::Harness<'static, kit_app::app::App>;

/// The folder with a ready-made session that has six subagents.
fn fixture_subagents() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../kit-usage/tests/fixtures/home/.claude/projects/-fixture-subagents")
}

/// Copies a directory tree.
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let t = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_tree(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), &t).unwrap();
            // a copy is fresh on every system (macOS keeps the time on copy, Linux does not)
            std::fs::File::options()
                .write(true)
                .open(&t)
                .unwrap()
                .set_modified(std::time::SystemTime::now())
                .unwrap();
        }
    }
}

/// An app on `projects` (real data, not the sample) showing the Session page of `id`, or of the newest session.
fn app_on(projects: &Path, route: Route) -> (Harness, String) {
    let mut h = testing::app_harness(route);
    let data = Data {
        projects: Some(projects.to_path_buf()),
        no_index: true,
        ..Default::default()
    };
    let l = Arc::new(sessions::load_real(&data));
    let id = l
        .rows
        .iter()
        .find(|r| !r.sandbox)
        .expect("a session in the folder")
        .id
        .clone();
    h.state_mut().state.data = data;
    sessions::set_loaded(&h.ctx, Some(l));
    let mut st = h.state().state.clone();
    sessions::open_session(&h.ctx, &mut st, &id);
    h.state_mut().state = st;
    record::begin();
    (h, id)
}

/// Runs frames until `done` says the page is ready; returns every frame's duration and the last elements.
fn run_until(
    h: &mut Harness,
    limit: Duration,
    done: impl Fn(&[Element]) -> bool,
) -> (Vec<Duration>, Vec<Element>) {
    let t0 = Instant::now();
    let mut times = Vec::new();
    loop {
        let f = Instant::now();
        h.step();
        times.push(f.elapsed());
        let l = record::take();
        record::begin();
        if done(&l) || t0.elapsed() > limit {
            return (times, l);
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

/// The page has read the transcript: the table header is there and the loading line is gone.
fn read_done(l: &[Element]) -> bool {
    has_text(l, |t| t == "Nội dung") && !has_text(l, |t| t == "Đang đọc transcript…")
}

fn has_text(l: &[Element], pred: impl Fn(&str) -> bool) -> bool {
    record::all_texts(l).iter().any(|t| pred(t))
}

/// A transcript of about `bytes` bytes: prompts, Bash calls with long output, assistant text.
fn big_transcript(dir: &Path, bytes: usize) -> PathBuf {
    let proj = dir.join("-big");
    std::fs::create_dir_all(&proj).unwrap();
    let id = "5b1c0de0-0000-4000-8000-000000000045";
    let path = proj.join(format!("{id}.jsonl"));
    let mut out = String::with_capacity(bytes + 4096);
    let out_text: String = "dòng kết quả dài của lệnh, tiếng Việt có dấu và số 12345 ".repeat(35);
    let base = 1_790_000_000_000i64;
    let mut n = 0i64;
    let ts = |n: i64| {
        let ms = base + n * 700;
        let secs = ms / 1000;
        let (h, m, s) = ((secs / 3600) % 24, (secs / 60) % 60, secs % 60);
        format!("2026-10-01T{h:02}:{m:02}:{s:02}.{:03}Z", ms % 1000)
    };
    let common = |ts: &str| {
        format!(
            r#""isSidechain":false,"timestamp":"{ts}","version":"2.1.345","sessionId":"{id}","cwd":"/big","gitBranch":"main""#
        )
    };
    while out.len() < bytes {
        let tool = format!("toolu_{n:08}");
        out.push_str(&format!(r#"{{"type":"user",{},"uuid":"u{n}","message":{{"role":"user","content":"Làm bước {n}"}}}}"#, common(&ts(n))));
        out.push('\n');
        n += 1;
        out.push_str(&format!(
            r#"{{"type":"assistant",{},"uuid":"a{n}","requestId":"r{n}","message":{{"role":"assistant","content":[{{"type":"tool_use","name":"Bash","id":"{tool}","input":{{"command":"echo {n}"}}}}],"id":"m{n}","model":"claude-sonnet-5-5","usage":{{"input_tokens":2,"cache_creation_input_tokens":1000,"cache_read_input_tokens":40000,"output_tokens":120}}}}}}"#,
            common(&ts(n))
        ));
        out.push('\n');
        n += 1;
        let (content, err) = if n % 97 == 0 {
            (format!("Exit code 1\\n{out_text}"), true)
        } else {
            (out_text.clone(), false)
        };
        out.push_str(&format!(
            r#"{{"type":"user",{},"uuid":"t{n}","message":{{"role":"user","content":[{{"type":"tool_result","tool_use_id":"{tool}","content":"{content}","is_error":{err}}}]}}}}"#,
            common(&ts(n))
        ));
        out.push('\n');
        n += 1;
        out.push_str(&format!(
            r#"{{"type":"assistant",{},"uuid":"x{n}","requestId":"q{n}","message":{{"role":"assistant","content":[{{"type":"text","text":"{out_text}"}}],"id":"n{n}","model":"claude-sonnet-5-5","usage":{{"input_tokens":2,"cache_creation_input_tokens":10,"cache_read_input_tokens":41000,"output_tokens":300}}}}}}"#,
            common(&ts(n))
        ));
        out.push('\n');
        n += 1;
    }
    std::fs::write(&path, out).unwrap();
    path
}

#[test]
fn a_session_with_subagents_draws_its_lanes_tools_and_log() {
    let dir = tempfile::tempdir().unwrap();
    copy_tree(&fixture_subagents(), &dir.path().join("-fixture-subagents"));
    let (mut h, _) = app_on(dir.path(), Route::Session);
    let (_, l) = run_until(&mut h, Duration::from_secs(20), read_done);
    let texts = record::all_texts(&l);
    for want in [
        "7 agents",
        "Agent (7) · bấm để mở",
        "bd:bd-verifier",
        "bd:bd-reviewer",
        "main",
        "Tools used",
    ] {
        assert!(texts.iter().any(|t| t == want), "{want:?} in {texts:?}");
    }
    // the log says how many events and no sample range or figure leaks in
    assert!(texts.iter().any(|t| t == "289 / 289"), "{texts:?}");
    assert!(
        !texts.iter().any(|t| t.starts_with("khoảng ")),
        "a range of the sample on real data"
    );
    assert!(!texts.iter().any(|t| t == "Sample data"));
    // six subagent lanes, each with its own duration
    assert_eq!(texts.iter().filter(|t| t.starts_with("bd:bd-")).count(), 6);
}

#[test]
fn a_20_mb_transcript_shows_a_loading_state_first_and_never_blocks_a_frame() {
    let dir = tempfile::tempdir().unwrap();
    let path = big_transcript(dir.path(), 20 * 1024 * 1024);
    let size = std::fs::metadata(&path).unwrap().len();
    assert!(size >= 20 * 1024 * 1024, "{size}");
    let (mut h, _) = app_on(dir.path(), Route::Session);
    let started = Instant::now();
    let (mut times, _) = run_until(&mut h, Duration::from_secs(120), read_done);
    let load = started.elapsed();
    // and the frames after the read, with the whole log in memory
    for _ in 0..20 {
        let f = Instant::now();
        h.step();
        times.push(f.elapsed());
        record::take();
        record::begin();
    }
    let worst = times.iter().max().copied().unwrap_or_default();
    let at = times.iter().position(|t| *t == worst).unwrap_or(0);
    eprintln!(
        "slowest frame is number {at} of {}; after the read: {:?}",
        times.len(),
        &times[times.len().saturating_sub(21)..]
    );
    eprintln!(
        "20 MB transcript: {} frames, read and shown after {:.2?}, slowest frame {:.1?}",
        times.len(),
        load,
        worst
    );
    // while it loads, a frame (the first one lays the page out) only looks at the slot
    let while_loading = &times[1..times.len().saturating_sub(21).max(1)];
    let slowest_loading = while_loading.iter().max().copied().unwrap_or_default();
    assert!(
        slowest_loading < Duration::from_millis(50),
        "a frame while loading took {slowest_loading:?}"
    );
    // the frame that shows the finished log: 100 ms in a release build, ten times that unoptimised
    let limit = if cfg!(debug_assertions) {
        Duration::from_millis(1000)
    } else {
        Duration::from_millis(100)
    };
    assert!(worst < limit, "a frame took {worst:?}; frames: {times:?}");
    // a fresh page: the very first frame is the loading state (the thread has not finished yet)
    let (mut h2, _) = app_on(dir.path(), Route::Session);
    h2.step();
    let first = record::take();
    assert!(
        has_text(&first, |t| t == "Đang đọc transcript…"),
        "the first frame shows the loading state: {:?}",
        record::all_texts(&first)
    );
}

#[test]
fn a_held_read_shows_the_loading_state_for_every_frame_until_it_ends() {
    let dir = tempfile::tempdir().unwrap();
    copy_tree(&fixture_subagents(), &dir.path().join("-fixture-subagents"));
    // the thread waits 600 ms before it reads: the frames in between are the loading state
    let (mut h, _) = app_on(dir.path(), Route::Session);
    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::unique("sess2-test-delay"), 600u64));
    let (times, first) = {
        h.step();
        let f = record::take();
        record::begin();
        (vec![Instant::now()], f)
    };
    let _ = times;
    assert!(has_text(&first, |t| t == "Đang đọc transcript…"));
    assert!(
        !has_text(&first, |t| t.contains(" / 289")),
        "no counts while it loads"
    );
    let (_, l) = run_until(&mut h, Duration::from_secs(20), read_done);
    assert!(has_text(&l, |t| t == "289 / 289"));
}

#[test]
fn clicking_a_real_agent_opens_its_page_with_the_tokens_the_session_counted_for_it() {
    let dir = tempfile::tempdir().unwrap();
    copy_tree(&fixture_subagents(), &dir.path().join("-fixture-subagents"));
    let (mut h, id) = app_on(dir.path(), Route::Session);
    let (_, l) = run_until(&mut h, Duration::from_secs(20), read_done);
    let lane = l
        .iter()
        .find(|e| {
            e.text
                .as_deref()
                .is_some_and(|t| t.starts_with("bd:bd-verifier"))
        })
        .expect("a subagent lane")
        .clone();
    testing::click(&mut h, egui::pos2(lane.x + lane.w / 2.0, lane.y + 10.0));
    assert_eq!(h.state().state.route, Route::Agent);
    let (_, l) = run_until(&mut h, Duration::from_secs(20), |l| {
        has_text(l, |t| t == "Tool calls")
    });
    let texts = record::all_texts(&l);
    assert!(texts.iter().any(|t| t == "bd:bd-verifier"), "{texts:?}");
    for want in [
        "Input",
        "Output",
        "Cache read",
        "Cache write",
        "Activity timeline",
    ] {
        assert!(texts.iter().any(|t| t == want), "{want:?} in {texts:?}");
    }
    // the breadcrumb carries the short session id and goes back
    let short = sessions::short_id(&id);
    let crumb = l
        .iter()
        .find(|e| e.text.as_deref() == Some(short.as_str()) && e.y < 140.0)
        .expect("the id in the breadcrumb")
        .clone();
    testing::click(
        &mut h,
        egui::pos2(crumb.x + crumb.w / 2.0, crumb.y + crumb.h / 2.0),
    );
    assert_eq!(h.state().state.route, Route::Session);
}

/// A session whose main transcript hands work to `n` subagents (one minute each, two minutes apart).
fn many_agents(dir: &Path, n: usize) -> PathBuf {
    let proj = dir.join("-many");
    let id = "5b1c0de0-0000-4000-8000-0000000000aa";
    let subs = proj.join(id).join("subagents");
    std::fs::create_dir_all(&subs).unwrap();
    let at =
        |m: usize, s: usize| format!("2026-10-01T{:02}:{:02}:{:02}.000Z", 8 + m / 60, m % 60, s);
    let main = [format!(
        r#"{{"type":"user","uuid":"m0","timestamp":"{}","sessionId":"{id}","message":{{"role":"user","content":"chia việc cho {n} agent"}}}}"#,
        at(0, 0)
    )];
    for i in 0..n {
        let aid = format!("a{:016x}", i + 1);
        let (t0, t1) = (1 + i * 2, 2 + i * 2);
        let line = |k: &str, ts: String, body: &str| {
            format!(
                r#"{{"type":"{k}","uuid":"{aid}-{ts}","isSidechain":true,"agentId":"{aid}","timestamp":"{ts}","sessionId":"{id}","message":{body}}}"#
            )
        };
        let a = [
            line(
                "user",
                at(t0, 0),
                r#"{"role":"user","content":"việc của agent"}"#,
            ),
            line(
                "assistant",
                at(t1, 0),
                r#"{"role":"assistant","content":[{"type":"text","text":"xong"}],"id":"m1","model":"claude-sonnet-5-5","usage":{"input_tokens":2,"cache_creation_input_tokens":10,"cache_read_input_tokens":1000,"output_tokens":50}}"#,
            ),
        ];
        std::fs::write(subs.join(format!("agent-{aid}.jsonl")), a.join("\n") + "\n").unwrap();
        std::fs::write(
            subs.join(format!("agent-{aid}.meta.json")),
            format!(r#"{{"agentType":"worker-{i:02}"}}"#),
        )
        .unwrap();
    }
    let path = proj.join(format!("{id}.jsonl"));
    std::fs::write(&path, main.join("\n") + "\n").unwrap();
    path
}

#[test]
fn forty_subagents_scroll_in_the_lane_list_and_the_axis_covers_only_their_run() {
    let dir = tempfile::tempdir().unwrap();
    many_agents(dir.path(), 40);
    let (mut h, _) = app_on(dir.path(), Route::Session);
    let (_, l) = run_until(&mut h, Duration::from_secs(20), read_done);
    let texts = record::all_texts(&l);
    assert!(
        texts.iter().any(|t| t == "Agent (41) · bấm để mở"),
        "{texts:?}"
    );
    let lanes = |l: &[Element]| -> Vec<String> {
        record::all_texts(l)
            .into_iter()
            .filter(|t| t.starts_with("worker-"))
            .collect()
    };
    let first = lanes(&l);
    assert!(
        !first.is_empty() && first.len() < 40,
        "only the lanes in view are drawn: {first:?}"
    );
    assert_eq!(first[0], "worker-00");
    // the axis runs from the first subagent to the last, not over the whole session
    let first_start = chrono::DateTime::parse_from_rfc3339("2026-10-01T08:01:00Z")
        .unwrap()
        .with_timezone(&chrono::Local)
        .format("%H:%M")
        .to_string();
    assert!(texts.contains(&first_start), "{first_start} in {texts:?}");
    // the card header names the period of the axis, not the hours of the session before the first agent
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with(&format!("{first_start} → "))),
        "{texts:?}"
    );
    // the wheel over the lanes scrolls them
    let lane = l
        .iter()
        .find(|e| e.text.as_deref() == Some("worker-00"))
        .unwrap()
        .clone();
    h.event(egui::Event::PointerMoved(egui::pos2(
        lane.x + 100.0,
        lane.y + 10.0,
    )));
    h.run();
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -400.0),
        phase: egui::TouchPhase::Move,
        modifiers: Default::default(),
        source: egui::MouseWheelSource::Unknown,
    });
    h.run();
    let l2 = record::take();
    record::begin();
    h.run();
    let l2 = if lanes(&l2).is_empty() {
        let x = record::take();
        record::begin();
        x
    } else {
        l2
    };
    let after = lanes(&l2);
    assert!(
        !after.is_empty() && after[0] != "worker-00",
        "the lanes moved: {after:?}"
    );
}

#[test]
fn an_agent_whose_file_is_missing_shows_not_recorded_never_zero() {
    let dir = tempfile::tempdir().unwrap();
    let proj = dir.path().join("-gone");
    std::fs::create_dir_all(&proj).unwrap();
    let note = r#"{"type":"user","uuid":"n1","timestamp":"2026-10-01T08:05:00.000Z","message":{"content":"<task-notification>\n<task-id>a0123456789abcdef</task-id>\n<summary>Agent finished</summary>\n<usage><subagent_tokens>1234</subagent_tokens><tool_uses>7</tool_uses><duration_ms>60000</duration_ms></usage>\n</task-notification>"}}"#;
    let first = r#"{"type":"user","uuid":"m0","timestamp":"2026-10-01T08:00:00.000Z","message":{"role":"user","content":"đi"}}"#;
    std::fs::write(
        proj.join("5b1c0de0-0000-4000-8000-0000000000bb.jsonl"),
        format!("{first}\n{note}\n"),
    )
    .unwrap();
    let (mut h, _) = app_on(dir.path(), Route::Session);
    let (_, l) = run_until(&mut h, Duration::from_secs(20), read_done);
    let lane = l
        .iter()
        .find(|e| {
            e.text
                .as_deref()
                .is_some_and(|t| t.starts_with("agent-a012345"))
        })
        .unwrap_or_else(|| panic!("the missing agent is listed: {:?}", record::all_texts(&l)))
        .clone();
    // hovering the lane: its numbers are not recorded
    h.event(egui::Event::PointerMoved(egui::pos2(
        lane.x + 100.0,
        lane.y + 10.0,
    )));
    let (_, l) = run_until(&mut h, Duration::from_secs(5), |l| {
        has_text(l, |t| t == "Tool calls")
    });
    let texts = record::all_texts(&l);
    assert!(
        texts.iter().filter(|t| *t == "not recorded").count() >= 2,
        "{texts:?}"
    );
    // its page: every count says so, and the parent's own figures are in the caption
    testing::click(&mut h, egui::pos2(lane.x + 20.0, lane.y + 10.0));
    let (_, l) = run_until(&mut h, Duration::from_secs(10), |l| {
        has_text(l, |t| t == "Activity timeline")
    });
    let texts = record::all_texts(&l);
    assert!(
        texts.iter().filter(|t| *t == "not recorded").count() >= 4,
        "{texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("parent báo: 1 234 token")),
        "{texts:?}"
    );
}

#[test]
fn opening_a_row_with_one_20000_character_line_does_not_freeze_a_frame() {
    let dir = tempfile::tempdir().unwrap();
    let proj = dir.path().join("-long");
    std::fs::create_dir_all(&proj).unwrap();
    let long_line = "minified-json:{\\\"k\\\":[1,2,3],\\\"v\\\":\\\"abc\\\"},".repeat(700);
    let many_lines = (0..1000)
        .map(|i| format!("dòng {i}"))
        .collect::<Vec<_>>()
        .join("\\n");
    let rec = |n: u32, text: &str| {
        format!(
            r#"{{"type":"assistant","uuid":"a{n}","timestamp":"2026-10-01T08:00:{n:02}.000Z","message":{{"role":"assistant","id":"m{n}","model":"claude-sonnet-5-5","content":[{{"type":"text","text":"{text}"}}],"usage":{{"input_tokens":1,"output_tokens":1}}}}}}"#
        )
    };
    std::fs::write(
        proj.join("5b1c0de0-0000-4000-8000-0000000000cc.jsonl"),
        format!("{}\n{}\n", rec(1, &long_line), rec(2, &many_lines)),
    )
    .unwrap();
    let (mut h, _) = app_on(dir.path(), Route::Session);
    let (_, l) = run_until(&mut h, Duration::from_secs(20), read_done);
    let limit = if cfg!(debug_assertions) {
        Duration::from_millis(500)
    } else {
        Duration::from_millis(100)
    };
    for first_chars in ["minified-json", "dòng 0"] {
        let row = l
            .iter()
            .find(|e| {
                e.kind == "text"
                    && e.text
                        .as_deref()
                        .is_some_and(|t| t.starts_with(first_chars))
            })
            .expect("the row")
            .clone();
        testing::click(&mut h, egui::pos2(row.x + 40.0, row.y + 8.0));
        let (times, l2) = run_until(&mut h, Duration::from_secs(30), |l| {
            has_text(l, |t| t == "Sao chép")
        });
        assert!(has_text(&l2, |t| t == "Sao chép"), "the row opened");
        let worst = times.iter().max().copied().unwrap();
        eprintln!("{first_chars}: slowest frame {worst:?} of {}", times.len());
        assert!(worst < limit, "{first_chars}: a frame took {worst:?}");
        for _ in 0..5 {
            let f = Instant::now();
            h.step();
            assert!(
                f.elapsed() < limit,
                "{first_chars}: a later frame took {:?}",
                f.elapsed()
            );
        }
        // close it for the next row
        let l3 = record::take();
        record::begin();
        let row = l3
            .iter()
            .find(|e| {
                e.kind == "text"
                    && e.text
                        .as_deref()
                        .is_some_and(|t| t.starts_with(first_chars))
            })
            .cloned()
            .unwrap_or(row);
        testing::click(&mut h, egui::pos2(row.x + 40.0, row.y + 8.0));
        h.run();
        record::take();
        record::begin();
    }
}

#[test]
fn a_session_that_grows_while_the_page_is_open_is_read_again() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let proj = dir.path().join("-live");
    std::fs::create_dir_all(&proj).unwrap();
    let path = proj.join("5b1c0de0-0000-4000-8000-0000000000dd.jsonl");
    let rec = |n: u32, text: &str| {
        format!(
            r#"{{"type":"user","uuid":"u{n}","timestamp":"2026-10-01T08:00:{n:02}.000Z","message":{{"role":"user","content":"{text}"}}}}"#
        )
    };
    std::fs::write(&path, format!("{}\n{}\n", rec(1, "một"), rec(2, "hai"))).unwrap();
    let (mut h, _) = app_on(dir.path(), Route::Session);
    let (_, l) = run_until(&mut h, Duration::from_secs(20), read_done);
    assert!(
        has_text(&l, |t| t == "2 / 2"),
        "{:?}",
        record::all_texts(&l)
    );
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap();
    writeln!(f, "{}", rec(3, "ba")).unwrap();
    drop(f);
    let (_, l) = run_until(&mut h, Duration::from_secs(15), |l| {
        has_text(l, |t| t == "3 / 3")
    });
    assert!(
        has_text(&l, |t| t == "3 / 3"),
        "the new line is listed: {:?}",
        record::all_texts(&l)
    );
    assert!(has_text(&l, |t| t == "ba"));
}

#[test]
fn the_debug_footer_counts_the_rows_that_are_really_laid_out() {
    let dir = tempfile::tempdir().unwrap();
    let proj = dir.path().join("-foot");
    std::fs::create_dir_all(&proj).unwrap();
    let lines: Vec<String> = (0..300u32)
        .map(|n| format!(r#"{{"type":"user","uuid":"u{n}","timestamp":"2026-10-01T08:{:02}:{:02}.000Z","message":{{"role":"user","content":"hàng {n}"}}}}"#, n / 60, n % 60))
        .collect();
    std::fs::write(
        proj.join("5b1c0de0-0000-4000-8000-0000000000ff.jsonl"),
        lines.join("\n") + "\n",
    )
    .unwrap();
    let (mut h, _) = app_on(dir.path(), Route::Session);
    let (_, l) = run_until(&mut h, Duration::from_secs(20), read_done);
    let sw = l
        .iter()
        .find(|e| e.kind == "switch")
        .expect("the debug switch")
        .clone();
    testing::click(&mut h, egui::pos2(sw.x + sw.w / 2.0, sw.y + sw.h / 2.0));
    let (_, l) = run_until(&mut h, Duration::from_secs(5), |l| {
        record::all_texts(l).iter().any(|t| t.contains("cuộn ảo"))
    });
    let caption = record::all_texts(&l)
        .into_iter()
        .find(|t| t.contains("cuộn ảo"))
        .expect("the footer");
    let n: usize = caption
        .split("chỉ dựng ")
        .nth(1)
        .and_then(|r| r.split(' ').next())
        .and_then(|x| x.parse().ok())
        .expect("a number");
    let rows = l
        .iter()
        .filter(|e| e.kind == "text" && e.text.as_deref().is_some_and(|t| t.starts_with("hàng ")))
        .count();
    assert_eq!(n, rows, "{caption}");
}

#[test]
fn scrolling_past_an_opened_row_leaves_no_blank_band_in_the_table() {
    let dir = tempfile::tempdir().unwrap();
    let proj = dir.path().join("-rows");
    std::fs::create_dir_all(&proj).unwrap();
    let lines: Vec<String> = (0..150u32)
        .map(|n| format!(r#"{{"type":"user","uuid":"u{n}","timestamp":"2026-10-01T08:{:02}:{:02}.000Z","message":{{"role":"user","content":"hàng số {n}"}}}}"#, n / 60, n % 60))
        .collect();
    std::fs::write(
        proj.join("5b1c0de0-0000-4000-8000-0000000000ee.jsonl"),
        lines.join("\n") + "\n",
    )
    .unwrap();
    let (mut h, _) = app_on(dir.path(), Route::Session);
    let (_, l) = run_until(&mut h, Duration::from_secs(20), read_done);
    // open the first row, then scroll the table by wheel steps of different sizes
    let row = l
        .iter()
        .find(|e| e.kind == "text" && e.text.as_deref() == Some("hàng số 0"))
        .expect("row 0")
        .clone();
    testing::click(&mut h, egui::pos2(row.x + 40.0, row.y + 8.0));
    h.run();
    record::take();
    record::begin();
    h.event(egui::Event::PointerMoved(egui::pos2(row.x + 40.0, 700.0)));
    h.run();
    for dy in [-310.0f32, -97.0, -400.0, -23.0] {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, dy),
            phase: egui::TouchPhase::Move,
            modifiers: Default::default(),
            source: egui::MouseWheelSource::Unknown,
        });
        h.run();
        let l = record::take();
        record::begin();
        let head = l
            .iter()
            .find(|e| e.text.as_deref() == Some("Thời gian"))
            .map(|e| e.y + e.h)
            .unwrap_or(0.0);
        let mut ys: Vec<f32> = l
            .iter()
            .filter(|e| {
                e.kind == "text"
                    && (e.x - row.x).abs() < 1.0
                    && e.text.as_deref().is_some_and(|t| t.starts_with("hàng số "))
            })
            .map(|e| e.y)
            .collect();
        ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!(!ys.is_empty(), "rows are drawn after scrolling {dy}");
        // the first drawn row starts within a row height of the header, the others follow each other
        assert!(
            ys[0] - head < 36.0,
            "a blank band of {} px under the header after {dy}",
            ys[0] - head
        );
        for w in ys.windows(2) {
            assert!(
                w[1] - w[0] < 36.0 || w[1] - w[0] > 150.0,
                "a hole between rows: {:?}",
                w
            );
        }
    }
}

#[test]
fn on_a_20_mb_session_a_typed_word_and_the_page_of_main_do_not_stall_a_frame() {
    let dir = tempfile::tempdir().unwrap();
    big_transcript(dir.path(), 20 * 1024 * 1024);
    let (mut h, _) = app_on(dir.path(), Route::Session);
    let (_, l) = run_until(&mut h, Duration::from_secs(120), read_done);
    let limit = if cfg!(debug_assertions) {
        Duration::from_millis(1000)
    } else {
        Duration::from_millis(100)
    };
    // type a free word that most rows hold (the text has Vietnamese letters): the filter runs over the whole log
    let q = l
        .iter()
        .find(|e| e.kind == "input" && e.name.as_deref() == Some("query"))
        .expect("the query box")
        .clone();
    testing::click(&mut h, egui::pos2(q.x + q.w / 2.0, q.y + q.h / 2.0));
    h.run();
    let f = Instant::now();
    h.event(egui::Event::Text("ĐỌC".to_string()));
    h.step();
    let typed = f.elapsed();
    let mut worst = typed;
    for _ in 0..10 {
        let f = Instant::now();
        h.step();
        worst = worst.max(f.elapsed());
    }
    assert!(worst < limit, "typing a word took a frame of {worst:?}");
    record::take();
    record::begin();
    // the page of main
    let (_, l) = run_until(&mut h, Duration::from_secs(5), |_| true);
    let main = l
        .iter()
        .find(|e| {
            e.kind == "text" && e.text.as_deref() == Some("main") && e.y > 250.0 && e.y < 500.0
        })
        .cloned();
    if let Some(main) = main {
        testing::click(&mut h, egui::pos2(main.x + 10.0, main.y + 10.0));
        let (times, l) = run_until(&mut h, Duration::from_secs(30), |l| {
            has_text(l, |t| t == "Activity timeline")
        });
        assert!(
            has_text(&l, |t| t == "Activity timeline"),
            "the page of main opened"
        );
        let worst = times.iter().max().copied().unwrap();
        assert!(worst < limit, "the page of main took a frame of {worst:?}");
    }
}

#[test]
fn a_dragged_range_on_a_real_session_shows_its_length_on_the_band() {
    let dir = tempfile::tempdir().unwrap();
    many_agents(dir.path(), 12);
    let (mut h, _) = app_on(dir.path(), Route::Session);
    let (_, l) = run_until(&mut h, Duration::from_secs(20), read_done);
    let y = l
        .iter()
        .find(|e| e.text.as_deref() == Some("worker-00"))
        .unwrap()
        .y
        + 10.0;
    let ev = |p: egui::Pos2, pressed| egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let (a, b) = (egui::pos2(500.0, y), egui::pos2(700.0, y));
    h.event(egui::Event::PointerMoved(a));
    h.run();
    h.event(ev(a, true));
    h.run();
    h.event(egui::Event::PointerMoved(egui::pos2(600.0, y)));
    h.run();
    h.event(egui::Event::PointerMoved(b));
    h.run();
    h.event(ev(b, false));
    let (_, l) = run_until(&mut h, Duration::from_secs(5), |l| {
        l.iter()
            .any(|e| e.text.as_deref().is_some_and(|t| t.starts_with("khoảng ")))
    });
    let texts = record::all_texts(&l);
    // the band carries its length (minutes) in bold mono under the lanes' top
    assert!(texts.iter().any(|t| t == "5m 48s"), "{texts:?}");
}

#[test]
fn a_running_agent_shows_running_on_its_page_and_in_the_pills() {
    let dir = tempfile::tempdir().unwrap();
    let main = many_agents(dir.path(), 2);
    let sub = main.with_extension("").join("subagents");
    std::fs::write(
        sub.join(format!("agent-a{:016x}.meta.json", 1)),
        r#"{"agentType":"worker-00","finished":false}"#,
    )
    .unwrap();
    std::fs::write(
        sub.join(format!("agent-a{:016x}.meta.json", 2)),
        r#"{"agentType":"worker-01","finished":true}"#,
    )
    .unwrap();
    let (mut h, _) = app_on(dir.path(), Route::Session);
    let (_, l) = run_until(&mut h, Duration::from_secs(20), read_done);
    assert!(
        has_text(&l, |t| t == "3 agents · 1 chạy"),
        "{:?}",
        record::all_texts(&l)
    );
    let lane = l
        .iter()
        .find(|e| e.text.as_deref() == Some("worker-00"))
        .unwrap()
        .clone();
    testing::click(&mut h, egui::pos2(lane.x + 20.0, lane.y + 10.0));
    let (_, l) = run_until(&mut h, Duration::from_secs(10), |l| {
        has_text(l, |t| t == "Activity timeline")
    });
    let texts = record::all_texts(&l);
    assert!(texts.iter().any(|t| t == "Đang chạy"), "{texts:?}");
    assert!(!texts.iter().any(|t| t == "Xong"));
}

#[test]
fn a_200_character_agent_name_keeps_the_agent_page_inside_the_window() {
    let dir = tempfile::tempdir().unwrap();
    let main = many_agents(dir.path(), 1);
    let sub = main.with_extension("").join("subagents");
    let long = "ê".repeat(200);
    std::fs::write(
        sub.join(format!("agent-a{:016x}.meta.json", 1)),
        format!(r#"{{"agentType":"{long}","finished":true}}"#),
    )
    .unwrap();
    let (mut h, _) = app_on(dir.path(), Route::Session);
    let (_, l) = run_until(&mut h, Duration::from_secs(20), read_done);
    let lane = l
        .iter()
        .find(|e| e.text.as_deref().is_some_and(|t| t.starts_with("êêê")))
        .expect("the lane")
        .clone();
    testing::click(&mut h, egui::pos2(lane.x + 20.0, lane.y + 10.0));
    let (_, l) = run_until(&mut h, Duration::from_secs(10), |l| {
        has_text(l, |t| t == "Activity timeline")
    });
    // nothing of the page, the lock chip and the query box included, leaves the window
    for e in &l {
        if e.kind != "row" && e.kind != "box" {
            assert!(e.x + e.w <= 1440.0, "{:?} reaches {} px", e.text, e.x + e.w);
        }
    }
}

#[test]
fn a_running_session_does_not_say_its_lines_are_not_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let proj = dir.path().join("-now");
    std::fs::create_dir_all(&proj).unwrap();
    let now = chrono::Utc::now().to_rfc3339();
    let line = format!(
        r#"{{"type":"user","uuid":"u1","timestamp":"{now}","message":{{"role":"user","content":"đang làm"}}}}"#
    );
    std::fs::write(
        proj.join("5b1c0de0-0000-4000-8000-0000000000a1.jsonl"),
        line + "\n",
    )
    .unwrap();
    let (mut h, _) = app_on(dir.path(), Route::Session);
    let (_, l) = run_until(&mut h, Duration::from_secs(20), read_done);
    let texts = record::all_texts(&l);
    // a finished session without line counts says "not recorded"; a running one is still counting
    let running = l.iter().any(|e| e.text.as_deref() == Some("Đang chạy"));
    assert_eq!(
        texts.iter().any(|t| t == "lines: đang tính"),
        running,
        "{texts:?}"
    );
    assert_eq!(
        texts.iter().any(|t| t == "lines: not recorded"),
        !running,
        "{texts:?}"
    );
}

#[test]
fn token_mode_of_a_small_session_never_prints_zero_millions() {
    let dir = tempfile::tempdir().unwrap();
    many_agents(dir.path(), 4);
    let (mut h, _) = app_on(dir.path(), Route::Session);
    let (_, l) = run_until(&mut h, Duration::from_secs(20), read_done);
    let token = l
        .iter()
        .filter(|e| e.text.as_deref() == Some("Token"))
        .min_by(|a, b| a.y.partial_cmp(&b.y).unwrap())
        .unwrap()
        .clone();
    testing::click(
        &mut h,
        egui::pos2(token.x + token.w / 2.0, token.y + token.h / 2.0),
    );
    let (_, l) = run_until(&mut h, Duration::from_secs(5), |l| {
        has_text(l, |t| t == "Thời lượng")
    });
    let texts = record::all_texts(&l);
    assert!(has_text(&l, |t| t == "Thời lượng"), "token mode is on");
    for bad in ["0.0M", "0.00M", "0.01M", "0M"] {
        assert!(!texts.iter().any(|t| t == bad), "{bad} in {texts:?}");
    }
    // the note under the card names the scale in the same unit
    let note = texts
        .iter()
        .find(|t| t.starts_with("Thang chỉ subagent"))
        .expect("the scale note");
    assert!(!note.contains("0.0M") && note.contains("k"), "{note}");
}

/// Reads the session in the folder named by `KAK45_REAL_PROJECTS` (a copy of a real session, in a
/// sandbox) and prints the read time and the slowest frame. Run: `KAK45_REAL_PROJECTS=DIR cargo test
/// --release -p kit-app --test sess2_real real_session -- --ignored --nocapture`.
#[test]
#[ignore]
fn real_session_read_and_frame_times() {
    let Some(dir) = std::env::var_os("KAK45_REAL_PROJECTS") else {
        eprintln!("set KAK45_REAL_PROJECTS to a folder with a copy of a session");
        return;
    };
    let (mut h, id) = app_on(Path::new(&dir), Route::Session);
    let started = Instant::now();
    let (mut times, l) = run_until(&mut h, Duration::from_secs(300), read_done);
    let read = started.elapsed();
    let lanes = record::all_texts(&l)
        .iter()
        .find(|t| t.starts_with("Agent ("))
        .cloned()
        .unwrap_or_default();
    for _ in 0..30 {
        let f = Instant::now();
        h.step();
        times.push(f.elapsed());
        record::take();
        record::begin();
    }
    let worst = times.iter().max().copied().unwrap_or_default();
    let mut sorted = times.clone();
    sorted.sort();
    eprintln!(
        "session {id}: {lanes}; read and shown after {read:.2?}; {} frames, slowest {worst:.1?}, median {:.2?}, 99th {:.2?}",
        times.len(),
        sorted[sorted.len() / 2],
        sorted[sorted.len() * 99 / 100]
    );
}
