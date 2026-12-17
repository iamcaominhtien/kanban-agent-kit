//! Reads a session off the UI thread. The first frame that needs a session starts a thread that
//! reads the transcript and its subagent files; every later frame only looks at the slot the thread
//! writes (progress, then the finished log), so a 20 MB transcript never blocks a frame.

use egui::{Context, Id};
use kit_usage::session_log::{self, Progress, SessionLog};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Where a read stands.
#[derive(Clone)]
pub enum Slot {
    /// Still reading: files done and in all.
    Loading(Progress),
    /// Finished.
    Ready(Arc<SessionLog>),
}

/// The slot of a transcript, started on the first call. `delay_ms` makes the thread wait first
/// (a test uses it to hold the loading state).
pub fn request(ctx: &Context, main: &Path, delay_ms: u64) -> Slot {
    let id = Id::unique(("sess2-load", main.to_path_buf()));
    let cell: Arc<Mutex<Slot>> = match ctx.data(|d| d.get_temp::<Arc<Mutex<Slot>>>(id)) {
        Some(c) => c,
        None => {
            let total = session_log::count_files(main);
            let cell = Arc::new(Mutex::new(Slot::Loading(Progress { done: 0, total })));
            ctx.data_mut(|d| d.insert_temp(id, cell.clone()));
            let (c2, ctx2, path): (Arc<Mutex<Slot>>, Context, PathBuf) =
                (cell.clone(), ctx.clone(), main.to_path_buf());
            std::thread::spawn(move || {
                if delay_ms > 0 {
                    std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                }
                let log = session_log::load(&path, &mut |p| {
                    if let Ok(mut g) = c2.lock() {
                        *g = Slot::Loading(p);
                    }
                    ctx2.request_repaint();
                });
                if let Ok(mut g) = c2.lock() {
                    *g = Slot::Ready(Arc::new(log));
                }
                ctx2.request_repaint();
            });
            cell
        }
    };
    let s = cell.lock().map(|g| g.clone());
    match s {
        Ok(s) => {
            if matches!(s, Slot::Loading(_)) {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            s
        }
        Err(_) => Slot::Loading(Progress::default()),
    }
}
