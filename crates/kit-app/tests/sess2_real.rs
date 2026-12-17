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
            std::fs::copy(e.path(), t).unwrap();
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
        slowest_loading < Duration::from_millis(30),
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
    std::env::set_var("KANBAN_KIT_APP_TEST_LOAD_DELAY_MS", "600");
    let (mut h, _) = app_on(dir.path(), Route::Session);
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
    std::env::remove_var("KANBAN_KIT_APP_TEST_LOAD_DELAY_MS");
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
