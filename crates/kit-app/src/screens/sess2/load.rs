//! Reads a session off the UI thread, again when its files grow; only a few logs stay in memory.

use egui::{Context, Id};
use kit_usage::session_log::{self, Progress, SessionLog};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// Reads that are running now (the headless renderer waits for them before it draws).
static RUNNING: AtomicUsize = AtomicUsize::new(0);

/// How many logs stay in memory (the least recently opened go first).
const KEEP: usize = 4;

/// The least time between two reads of a log that keeps growing.
const REREAD_EVERY: Duration = Duration::from_secs(2);

/// Counts a read as running while it lives (also when the thread panics).
struct Running;

impl Drop for Running {
    /// The read is over.
    fn drop(&mut self) {
        RUNNING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Whether a transcript is being read on a thread.
pub fn reading() -> bool {
    RUNNING.load(Ordering::SeqCst) > 0
}

/// Where a read stands.
#[derive(Clone)]
pub enum Slot {
    /// Still reading: files done and in all.
    Loading(Progress),
    /// Finished.
    Ready(Arc<SessionLog>),
}

/// The size and write time of a transcript: when they change, the log is read again.
type Stamp = (u64, Option<SystemTime>);

/// What the thread and the frames share for one transcript.
struct Cell {
    /// The log, or how far the first read is.
    slot: Slot,
    /// The stamp of the file when the last read began.
    stamp: Stamp,
    /// A read is running.
    busy: bool,
    /// When the last read began.
    started: Instant,
    /// When the files were last looked at.
    checked: Instant,
}

/// The size and newest write time of the main transcript and its subagent files together.
fn stamp_of(main: &Path) -> Stamp {
    let mut len = 0u64;
    let mut newest: Option<SystemTime> = None;
    let mut add = |p: &Path| {
        if let Ok(m) = std::fs::metadata(p) {
            len += m.len();
            newest = newest.max(m.modified().ok());
        }
    };
    add(main);
    if let Ok(rd) = std::fs::read_dir(main.with_extension("").join("subagents")) {
        for e in rd.flatten() {
            add(&e.path());
        }
    }
    (len, newest)
}

/// Whether a stamp is of files written in the last 30 minutes (a session that may still go on).
fn is_live(stamp: &Stamp) -> bool {
    stamp
        .1
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|d| d < Duration::from_secs(30 * 60))
}

/// Starts a read of `path` on a thread; the result lands in `cell`.
fn spawn(cell: Arc<Mutex<Cell>>, ctx: Context, path: PathBuf, delay_ms: u64) {
    RUNNING.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        let _running = Running;
        if delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(delay_ms));
        }
        let (c2, ctx2) = (cell.clone(), ctx.clone());
        // a panic in the reader must not leave the page loading for ever
        let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            session_log::load(&path, &mut |p| {
                if let Ok(mut g) = c2.lock() {
                    if matches!(g.slot, Slot::Loading(_)) {
                        g.slot = Slot::Loading(p);
                    }
                }
                ctx2.request_repaint();
            })
        }));
        if let Ok(mut g) = cell.lock() {
            // a panic keeps the log on screen when there is one
            match (read, &g.slot) {
                (Ok(log), _) => g.slot = Slot::Ready(Arc::new(log)),
                (Err(_), Slot::Ready(_)) => {}
                (Err(_), _) => g.slot = Slot::Ready(Arc::new(SessionLog::default())),
            }
            g.busy = false;
        }
        ctx.request_repaint();
    });
}

/// The slot of a transcript, read on a thread from the first call; `delay_ms` holds it (tests).
pub fn request(ctx: &Context, main: &Path, delay_ms: u64) -> Slot {
    let id = Id::unique(("sess2-load", main.to_path_buf()));
    let lru = Id::unique("sess2-load-lru");
    let cell: Arc<Mutex<Cell>> = match ctx.data(|d| d.get_temp::<Arc<Mutex<Cell>>>(id)) {
        Some(c) => c,
        None => {
            let total = session_log::count_files(main);
            let cell = Arc::new(Mutex::new(Cell {
                slot: Slot::Loading(Progress { done: 0, total }),
                stamp: stamp_of(main),
                busy: true,
                started: Instant::now(),
                checked: Instant::now(),
            }));
            ctx.data_mut(|d| {
                d.insert_temp(id, cell.clone());
                let mut paths: Vec<PathBuf> = d.get_temp(lru).unwrap_or_default();
                paths.retain(|p| p != main);
                paths.push(main.to_path_buf());
                while paths.len() > KEEP {
                    let gone = paths.remove(0);
                    d.remove::<Arc<Mutex<Cell>>>(Id::unique(("sess2-load", gone)));
                }
                d.insert_temp(lru, paths);
            });
            spawn(cell.clone(), ctx.clone(), main.to_path_buf(), delay_ms);
            cell
        }
    };
    // the log in use is the last one to go
    ctx.data_mut(|d| {
        if let Some(mut paths) = d.get_temp::<Vec<PathBuf>>(lru) {
            if paths.last().map(PathBuf::as_path) != Some(main) {
                paths.retain(|p| p != main);
                paths.push(main.to_path_buf());
                d.insert_temp(lru, paths);
            }
        }
    });
    let Ok(mut g) = cell.lock() else {
        return Slot::Loading(Progress::default());
    };
    // the files grew or changed: read again in the background, the old log stays until then
    let mut live = false;
    if !g.busy && g.checked.elapsed() >= Duration::from_secs(1) {
        g.checked = Instant::now();
        let now = stamp_of(main);
        live = is_live(&now);
        if now != g.stamp && g.started.elapsed() >= REREAD_EVERY {
            g.busy = true;
            g.stamp = now;
            g.started = Instant::now();
            spawn(cell.clone(), ctx.clone(), main.to_path_buf(), 0);
        }
    }
    live |= is_live(&g.stamp);
    if matches!(g.slot, Slot::Loading(_)) || g.busy {
        ctx.request_repaint_after(Duration::from_millis(50));
    } else if live {
        // no input may come while the user reads a session that is still being written (a long
        // command can keep it quiet for minutes): look again every second
        ctx.request_repaint_after(Duration::from_secs(1));
    }
    g.slot.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stamp_changes_when_only_a_subagent_file_grows_and_a_fresh_one_is_live() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("s.jsonl");
        std::fs::write(&main, "{}\n").unwrap();
        let sub = d.path().join("s/subagents");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("agent-a1.jsonl"), "{}\n").unwrap();
        let before = stamp_of(&main);
        assert!(
            is_live(&before),
            "files written a moment ago are a session in progress"
        );
        std::fs::write(sub.join("agent-a1.jsonl"), "{}\n{}\n").unwrap();
        assert_ne!(stamp_of(&main), before, "a grown subagent file is a change");
        // files written an hour ago are not live
        let old = std::time::SystemTime::now() - Duration::from_secs(3 * 3600);
        for f in [main.clone(), sub.join("agent-a1.jsonl")] {
            std::fs::File::options()
                .write(true)
                .open(f)
                .unwrap()
                .set_modified(old)
                .unwrap();
        }
        assert!(!is_live(&stamp_of(&main)));
    }
}
