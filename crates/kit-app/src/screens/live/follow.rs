//! The real data of the Live screen: find the transcript written in the last two minutes, follow
//! it by byte offset (`kit_usage::live::Follower`, one poll reads only what was appended) and turn
//! what it holds into the same `Data` the sample fills. The state lives in the egui context, so a
//! frame only reads it; polls happen on a clock of their own, a second apart, and never while
//! following is paused.

use crate::sample::live::{Agent, AgentState, Banner, Data, Event, Tone};
use crate::screens::sessions::{self, Status};
use crate::state::State;
use egui::Context;
use kit_usage::live::{Follower, PollError};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A transcript written to in this many seconds is a running session ("no transcript written in
/// the last 120 s" is the empty state).
pub const RUNNING_WINDOW_S: u64 = 120;
/// How long the app waits between two polls of the followed file.
pub const POLL_EVERY: Duration = Duration::from_secs(1);
/// How long the app waits before it reads the subagents of the followed session again.
pub const SUBS_EVERY: Duration = Duration::from_secs(60);
/// How long the app waits between two looks for a running session.
pub const SCAN_EVERY: Duration = Duration::from_secs(2);
/// Events newer than this keep the pulse and the sticker moving; after it the screen is still.
pub const ACTIVE_FOR: Duration = Duration::from_secs(6);
/// Events shown in the stream.
pub const MAX_EVENTS: usize = 8;

/// What follows a transcript: the follower, the events it produced, and what it has to say.
struct Follow {
    /// The followed file.
    path: PathBuf,
    /// Reads what was appended.
    follower: Follower,
    /// Every event so far, oldest first (`kind` from the transcript, local time of day).
    events: Vec<Event>,
    /// The subagents of the session, read on a thread of their own and again now and then.
    subs: Arc<Mutex<Vec<Agent>>>,
    /// When the subagents were last asked for.
    subs_at: Option<Instant>,
    /// A read of the subagents is running.
    subs_busy: Arc<std::sync::atomic::AtomicBool>,
    /// `restarted` or `transcript gone`, when the follower has said so.
    notice: Option<String>,
    /// The file was deleted: nothing is read any more.
    gone: bool,
    /// Bytes the latest poll read.
    last_bytes: u64,
    /// When the file was last seen written to.
    last_write: Option<std::time::SystemTime>,
}

/// The state of the screen between frames.
#[derive(Default)]
struct Ctl {
    /// Where the data comes from; a change starts again.
    source: Option<(Option<PathBuf>, bool)>,
    /// The session being followed, if any.
    follow: Option<Follow>,
    /// Following is paused: nothing is read until it is resumed.
    paused: bool,
    /// When the file was last polled.
    last_poll: Option<Instant>,
    /// When a session was last looked for.
    last_scan: Option<Instant>,
    /// When the last event arrived.
    last_event: Option<Instant>,
}

/// The shared cell of this context.
fn cell(ctx: &Context) -> Arc<Mutex<Ctl>> {
    let id = egui::Id::unique("live-ctl");
    ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(id, || Arc::new(Mutex::new(Ctl::default())))
            .clone()
    })
}

/// Runs `f` on the state.
fn with<R>(ctx: &Context, f: impl FnOnce(&mut Ctl) -> R) -> R {
    let c = cell(ctx);
    let mut g = c.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut g)
}

/// Whether following is paused.
pub fn paused(ctx: &Context) -> bool {
    with(ctx, |c| c.paused)
}

/// Pause or resume following; resuming reads at once what was appended meanwhile.
pub fn set_paused(ctx: &Context, on: bool) {
    with(ctx, |c| {
        c.paused = on;
        if !on {
            c.last_poll = None;
        }
    });
}

/// What a test can see of the follower.
#[derive(Clone, Debug, PartialEq)]
pub struct Status2 {
    /// The followed file.
    pub path: PathBuf,
    /// The follower's byte offset.
    pub offset: u64,
    /// Bytes the latest poll read.
    pub last_bytes: u64,
    /// Events the screen holds.
    pub events: usize,
    /// The notice, when there is one.
    pub notice: Option<String>,
    /// The file is gone.
    pub gone: bool,
}

/// What the follower is doing, or `None` when it follows nothing.
pub fn status(ctx: &Context) -> Option<Status2> {
    with(ctx, |c| {
        c.follow.as_ref().map(|f| Status2 {
            path: f.path.clone(),
            offset: f.follower.agg.offset,
            last_bytes: f.last_bytes,
            events: f.events.len(),
            notice: f.notice.clone(),
            gone: f.gone,
        })
    })
}

/// Whether events arrived lately: only then do the pulse and the sticker move.
pub fn active(ctx: &Context) -> bool {
    with(ctx, |c| {
        c.last_event.is_some_and(|t| t.elapsed() < ACTIVE_FOR)
    })
}

/// The folder that holds one folder of transcripts per project.
fn root_of(st: &State) -> Option<PathBuf> {
    st.data
        .projects
        .clone()
        .or_else(|| kit_core::paths::home_dir().map(|h| h.join(".claude").join("projects")))
}

/// The transcript written to most lately within the running window, if any.
pub fn newest_running(root: &Path) -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for proj in std::fs::read_dir(root).ok()?.flatten() {
        let Ok(files) = std::fs::read_dir(proj.path()) else {
            continue;
        };
        for f in files.flatten() {
            let p = f.path();
            if p.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            let Ok(m) = f.metadata().and_then(|m| m.modified()) else {
                continue;
            };
            let fresh = m
                .elapsed()
                .map(|a| a.as_secs() <= RUNNING_WINDOW_S)
                .unwrap_or(true);
            if fresh && best.as_ref().is_none_or(|(t, _)| m > *t) {
                best = Some((m, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// The time of day in the user's zone, `HH:MM:SS`.
fn clock(ts: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(ts)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%H:%M:%S")
                .to_string()
        })
        .unwrap_or_else(|_| ts.to_string())
}

/// The row of the stream for one event of the transcript.
fn event_of(ts: &str, kind: &str) -> Event {
    let (tone, text) = match kind {
        "thinking" => (Tone::Info, "main thinking"),
        "compact" => (Tone::Warning, "main context compact"),
        "hook_failed" => (Tone::Danger, "main hook failed"),
        "hook" => (Tone::Success, "main hook ran"),
        _ => (Tone::Info, "main event"),
    };
    Event {
        time: clock(ts),
        tone,
        text: text.to_string(),
    }
}

/// Seconds between two RFC 3339 times.
fn secs_between(a: &str, b: &str) -> Option<i64> {
    let p = |s| chrono::DateTime::parse_from_rfc3339(s).ok();
    Some((p(b)? - p(a)?).num_seconds())
}

/// `1h 10m`, or `42m`.
pub fn fmt_duration(secs: i64) -> String {
    let m = secs.max(0) / 60;
    if m >= 60 {
        format!("{}h {}m", m / 60, m % 60)
    } else {
        format!("{m}m")
    }
}

/// A follower for `path` whose session is named by the file, as the index names it: a fork or a
/// resume copies its parent's records first, and the first record's id would be the parent's.
fn fresh(path: &Path) -> Follower {
    let mut f = Follower::new(path.to_path_buf());
    f.agg.session_id = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    f
}

/// Starts following `path`: reads it once.
fn start(path: PathBuf) -> Follow {
    let mut f = Follow {
        follower: fresh(&path),
        path,
        events: Vec::new(),
        subs: Arc::default(),
        subs_at: None,
        subs_busy: Arc::default(),
        notice: None,
        gone: false,
        last_bytes: 0,
        last_write: None,
    };
    poll(&mut f);
    f
}

/// Reads the subagents of the followed session on a thread (the transcripts are read as the
/// Sessions screen reads them, which takes a while on a big folder); the screen shows them when
/// they are in.
fn refresh_subs(ctx: &Context, st: &State, f: &mut Follow) {
    use std::sync::atomic::Ordering;
    if f.gone
        || f.subs_busy.load(Ordering::SeqCst)
        || f.subs_at.is_some_and(|t| t.elapsed() < SUBS_EVERY)
    {
        return;
    }
    f.subs_at = Some(Instant::now());
    f.subs_busy.store(true, Ordering::SeqCst);
    let (data, id) = (st.data.clone(), f.follower.agg.session_id.clone());
    let (subs, busy, ctx) = (f.subs.clone(), f.subs_busy.clone(), ctx.clone());
    std::thread::spawn(move || {
        let l = sessions::load_real(&data);
        let mut found: Vec<Agent> = Vec::new();
        if let crate::screens::session::Outcome::Found(d) =
            crate::screens::session::detail_real(&l, &id)
        {
            found = d
                .agents
                .iter()
                .filter(|a| a.name != "main")
                .map(|a| Agent {
                    name: a.name.clone(),
                    state: match a.status {
                        Status::Running => AgentState::Running,
                        Status::Done => AgentState::Done,
                        Status::Error => AgentState::Failed,
                    },
                    tokens: a.tokens,
                })
                .collect();
        }
        let mut g = subs.lock().unwrap_or_else(|e| e.into_inner());
        if *g != found {
            *g = found;
            ctx.request_repaint();
        }
        busy.store(false, Ordering::SeqCst);
    });
}

/// One poll: what was appended becomes events; a replaced file starts again; a deleted one stops.
fn poll(f: &mut Follow) {
    if f.gone {
        return;
    }
    f.last_write = std::fs::metadata(&f.path).and_then(|m| m.modified()).ok();
    match f.follower.poll() {
        Ok(d) => {
            f.last_bytes = d.bytes;
            if d.restarted {
                // the follower started again from nothing: name its session by the file again
                // and read the file once more
                f.events.clear();
                f.follower = fresh(&f.path);
                f.notice = Some("restarted · đọc lại từ đầu".to_string());
                if let Ok(d2) = f.follower.poll() {
                    f.last_bytes = d2.bytes;
                }
            }
            let new: Vec<(String, String)> = std::mem::take(&mut f.follower.agg.events);
            // a file with more events than the transcript keeps shows its oldest: that is not news
            if new.len() < kit_usage::transcript::MAX_EVENTS {
                f.events.extend(new.iter().map(|(t, k)| event_of(t, k)));
            }
        }
        Err(PollError::Gone(_)) => {
            f.gone = true;
            f.last_bytes = 0;
            f.notice = Some("transcript gone · đã ngừng theo dõi".to_string());
        }
        Err(PollError::Io(_)) => f.last_bytes = 0,
    }
}

/// The banner and lists of what is followed.
fn data_of(f: &Follow) -> Data {
    let a = &f.follower.agg;
    let running = !f.gone
        && f.last_write
            .and_then(|t| t.elapsed().ok())
            .is_none_or(|e| e.as_secs() <= RUNNING_WINDOW_S);
    let mut by_model: Vec<(&String, u64)> = a
        .models
        .iter()
        .filter(|(m, _)| m.as_str() != "<synthetic>")
        .map(|(m, t)| (m, t.total()))
        .collect();
    by_model.sort_by_key(|(_, t)| std::cmp::Reverse(*t));
    let tokens: u64 = a.models.values().map(|t| t.total()).sum();
    let id = if a.session_id.is_empty() {
        f.path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    } else {
        a.session_id.clone()
    };
    let project_dir = f
        .path
        .parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let cost = match (a.own_cost_usd(), running) {
        (Some(u), _) => sessions::fmt_usd(u),
        (None, true) => "đang tính".to_string(),
        (None, false) => "chưa ghi".to_string(),
    };
    let duration = match (&a.first_ts, &a.last_ts) {
        (Some(x), Some(y)) => secs_between(x, y)
            .map(fmt_duration)
            .unwrap_or_else(|| "chưa ghi".into()),
        _ => "chưa ghi".to_string(),
    };
    let main_state = if running {
        AgentState::Running
    } else if a.pending_issue {
        AgentState::Failed
    } else {
        AgentState::Done
    };
    let mut agents = vec![Agent {
        name: "main".into(),
        state: main_state,
        tokens,
    }];
    agents.extend(
        f.subs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .cloned(),
    );
    let events = f.events.iter().rev().take(MAX_EVENTS).cloned().collect();
    Data {
        banner: Some(Banner {
            short_id: sessions::short_id(&id),
            id,
            project: sessions::project_name(a.cwd.as_deref(), &project_dir),
            model: by_model
                .first()
                .map(|(m, _)| sessions::short_model(m))
                .unwrap_or_else(|| "chưa ghi".into()),
            tokens,
            cost,
            duration,
            running,
        }),
        agents,
        events,
        notice: f.notice.clone(),
    }
}

/// Looks for a session, polls the one followed (unless paused) and returns what to draw, and when
/// the next look is due. The caller asks egui for a repaint then and not before: an idle screen
/// draws nothing.
pub fn data_for(ctx: &Context, st: &State) -> (Data, Option<Duration>) {
    let Some(root) = root_of(st) else {
        return (Data::default(), None);
    };
    let source = (st.data.projects.clone(), st.data.no_index);
    let c = cell(ctx);
    let mut g = c.lock().unwrap_or_else(|e| e.into_inner());
    if g.source.as_ref() != Some(&source) {
        g.source = Some(source);
        g.follow = None;
        g.last_scan = None;
        g.last_poll = None;
    }
    // the file's own clock, also while paused: a quiet session is not one that is paused
    if let Some(f) = g.follow.as_mut().filter(|f| !f.gone) {
        f.last_write = std::fs::metadata(&f.path).and_then(|m| m.modified()).ok();
    }
    let stale = g.follow.as_ref().is_some_and(|f| {
        f.gone
            || f.last_write
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|e| e.as_secs() > RUNNING_WINDOW_S)
    });
    // look again every few seconds: the session to follow is the newest one written lately
    if !g.paused && g.last_scan.is_none_or(|t| t.elapsed() >= SCAN_EVERY) {
        g.last_scan = Some(Instant::now());
        if let Some(p) = newest_running(&root) {
            let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
            let switch = match g.follow.as_ref() {
                None => true,
                // a file that was deleted and written again at the same path is a new start
                Some(f) if f.path == p => f.gone,
                Some(f) => f.gone || stale || modified(&p) > f.last_write,
            };
            if switch {
                let f = start(p);
                // what was already in the file is history, not news: the screen stays still until it grows
                g.last_event = None;
                g.follow = Some(f);
                g.last_poll = Some(Instant::now());
            }
        }
    }
    let paused = g.paused;
    if !paused {
        if let Some(f) = g.follow.as_mut() {
            refresh_subs(ctx, st, f);
        }
    }
    let due = g.last_poll.is_none_or(|t| t.elapsed() >= POLL_EVERY);
    if !paused && due {
        let was = g.follow.as_ref().map_or(0, |f| f.events.len());
        let restarted_before = g.follow.as_ref().and_then(|f| f.notice.clone());
        if let Some(f) = g.follow.as_mut() {
            poll(f);
        }
        let now_len = g.follow.as_ref().map_or(0, |f| f.events.len());
        let renotice = g.follow.as_ref().and_then(|f| f.notice.clone()) != restarted_before;
        if now_len != was || renotice {
            g.last_event = Some(Instant::now());
        }
        g.last_poll = Some(Instant::now());
    }
    let wait = if paused {
        None
    } else if g.follow.as_ref().is_some_and(|f| !f.gone) {
        Some(POLL_EVERY)
    } else {
        Some(SCAN_EVERY)
    };
    let data = g.follow.as_ref().map(data_of).unwrap_or_default();
    (data, wait)
}
