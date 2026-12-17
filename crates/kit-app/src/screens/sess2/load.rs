//! Reads a session off the UI thread. The first frame that needs a session starts a thread that
//! reads the transcript and its subagent files; every later frame only looks at the slot the thread
//! writes (progress, then the finished log), so a 20 MB transcript never blocks a frame. A log whose
//! file grew is read again in the background while the old one stays on screen; only a few logs are
//! kept in memory.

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
}

/// The size and write time of `p`.
fn stamp_of(p: &Path) -> Stamp {
    std::fs::metadata(p)
        .map(|m| (m.len(), m.modified().ok()))
        .unwrap_or((0, None))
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
        let log = read.unwrap_or_default();
        if let Ok(mut g) = cell.lock() {
            g.slot = Slot::Ready(Arc::new(log));
            g.busy = false;
        }
        ctx.request_repaint();
    });
}

/// The slot of a transcript, read on a thread from the first call; `delay_ms` holds it (tests).
pub fn request(ctx: &Context, main: &Path, delay_ms: u64) -> Slot {
    let id = Id::unique(("sess2-load", main.to_path_buf()));
    let lru = Id::unique("sess2-load-lru");
    let now = stamp_of(main);
    let cell: Arc<Mutex<Cell>> = match ctx.data(|d| d.get_temp::<Arc<Mutex<Cell>>>(id)) {
        Some(c) => c,
        None => {
            let total = session_log::count_files(main);
            let cell = Arc::new(Mutex::new(Cell {
                slot: Slot::Loading(Progress { done: 0, total }),
                stamp: now,
                busy: true,
                started: Instant::now(),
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
    let Ok(mut g) = cell.lock() else {
        return Slot::Loading(Progress::default());
    };
    // the file grew or changed: read it again in the background, the old log stays until then
    if !g.busy && g.stamp != now && g.started.elapsed() >= REREAD_EVERY {
        g.busy = true;
        g.stamp = now;
        g.started = Instant::now();
        spawn(cell.clone(), ctx.clone(), main.to_path_buf(), 0);
    }
    if matches!(g.slot, Slot::Loading(_)) || g.busy {
        ctx.request_repaint_after(Duration::from_millis(50));
    }
    g.slot.clone()
}
