//! The first read of the transcripts, on its own thread, with a progress popup over the window.
//! A big folder takes minutes to read the first time; the window stays alive and says so instead
//! of freezing. The index the read builds is kept here, and the screens start from it.

use crate::screens::usage::data::{open_index_with, Source};
use crate::state::State;
use crate::theme;
use crate::widgets::{dialog, meter, text};
use egui::{Context, Id, Rect};
use kit_usage::index::{Index, RefreshProgress};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Fewer bytes than this to read: the popup stays away, the read is over in a blink.
pub const POPUP_MIN_BYTES: u64 = 64 << 20;

/// The index the first read built, for the screens to take a copy of.
static WARM: Mutex<Option<Index>> = Mutex::new(None);

/// A first read that is running or done.
#[derive(Clone)]
struct Run {
    /// Bytes to read and bytes read.
    progress: Arc<RefreshProgress>,
    /// Set when the read has ended, with an index or with an error.
    finished: Arc<AtomicBool>,
    /// When the read began.
    began: Instant,
    /// Show the loading popup even when the folder is smaller than `POPUP_MIN_BYTES` (agent switch).
    force_popup: bool,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            progress: Arc::default(),
            finished: Arc::default(),
            began: Instant::now(),
            force_popup: false,
        }
    }
}

/// How far the first read has come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    /// Bytes read so far.
    pub done: u64,
    /// Bytes to read in all; 0 while the files are still being counted.
    pub total: u64,
    /// Seconds since the read began.
    pub elapsed: f32,
    /// True when triggered by an explicit Agent switch so the user always sees loading feedback.
    pub force_popup: bool,
}

/// Restart the startup read with a visible loading popup after switching agents in Settings.
pub fn restart_for_switch(ctx: &Context) {
    *WARM.lock().unwrap_or_else(|e| e.into_inner()) = None;
    ctx.data_mut(|d| {
        d.remove_temp::<Run>(Id::unique("startup-read"));
        d.insert_temp(Id::unique("startup-force-popup"), true);
    });
    ctx.request_repaint();
}

/// A copy of the index that the first read built for `root`, if it has one: the screens refresh
/// it (only new bytes are read) instead of reading every transcript again.
pub fn warm_index(root: &Path) -> Option<Index> {
    let guard = WARM.lock().unwrap_or_else(|e| e.into_inner());
    guard
        .as_ref()
        .filter(|i| i.root == Index::root_key(root))
        .cloned()
}

/// Starts the first read on the first call and says how far it is: `Some` while it runs (the
/// screens wait), `None` once it has ended, under `--sample`, or when this window does not use it.
pub fn gate(ctx: &Context, st: &State) -> Option<Progress> {
    if st.data.sample.is_some() || !st.startup_read {
        return None;
    }
    let id = Id::unique("startup-read");
    let run = match ctx.data(|d| d.get_temp::<Run>(id)) {
        Some(r) => r,
        None => {
            let force_popup = ctx.data_mut(|d| {
                let f = d
                    .get_temp::<bool>(Id::unique("startup-force-popup"))
                    .unwrap_or(false);
                d.remove_temp::<bool>(Id::unique("startup-force-popup"));
                f
            });
            let run = Run {
                progress: Arc::default(),
                finished: Arc::default(),
                began: Instant::now(),
                force_popup,
            };
            let src = Source {
                projects: st.data.projects.clone(),
                index: st.data.index.clone(),
                no_index: st.data.no_index,
                include_sandbox: true,
            };
            let (p, f, c) = (run.progress.clone(), run.finished.clone(), ctx.clone());
            std::thread::spawn(move || {
                let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    open_index_with(&src, Some(&p))
                }));
                if let Ok(Ok(idx)) = read {
                    *WARM.lock().unwrap_or_else(|e| e.into_inner()) = Some(idx);
                }
                f.store(true, Ordering::SeqCst);
                c.request_repaint();
            });
            ctx.data_mut(|d| d.insert_temp(id, run.clone()));
            run
        }
    };
    if run.finished.load(Ordering::SeqCst) {
        return None;
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(50));
    Some(Progress {
        done: run.progress.done.load(Ordering::SeqCst),
        total: run.progress.total.load(Ordering::SeqCst),
        elapsed: run.began.elapsed().as_secs_f32(),
        force_popup: run.force_popup,
    })
}

/// Bytes as `812 MB` or `7.0 GB`.
pub fn fmt_bytes(b: u64) -> String {
    const MB: f64 = 1_048_576.0;
    let mb = b as f64 / MB;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{mb:.0} MB")
    }
}

/// "còn khoảng N giây" from the pace so far, or a plain word before there is a pace.
pub fn eta_text(p: &Progress) -> String {
    if p.done == 0 || p.total == 0 || p.elapsed < 1.0 {
        return "đang tính thời gian".into();
    }
    let left = p.elapsed * (p.total.saturating_sub(p.done)) as f32 / p.done as f32;
    if left >= 90.0 {
        format!("còn khoảng {} phút", (left / 60.0).round() as u64)
    } else {
        format!("còn khoảng {} giây", left.ceil().max(1.0) as u64)
    }
}

/// The popup over `frame`: a spinner, what is being read, a meter and the time left. It shows
/// only for a read of at least `POPUP_MIN_BYTES`; the scrim dims the window behind it.
pub fn popup(ui: &mut egui::Ui, frame: Rect, p: &Progress) {
    if !p.force_popup && p.total < POPUP_MIN_BYTES {
        return;
    }
    let size = egui::vec2(440.0, 330.0);
    dialog::show(ui, "startup-read", frame, size, |ui, inner| {
        let cx = inner.center().x;
        spinner(ui, egui::pos2(cx, inner.min.y + 36.0), p.elapsed);
        let w = inner.width();
        let line = |y: f32| {
            Rect::from_min_size(
                egui::pos2(inner.min.x, inner.min.y + y),
                egui::vec2(w, 30.0),
            )
        };
        text::centered(
            ui,
            line(84.0),
            "Đang đọc log phiên",
            &theme::T_H2,
            theme::INK,
        );
        text::centered(
            ui,
            line(122.0),
            &format!(
                "Đang đọc {} / {} log trong thư mục phiên.",
                fmt_bytes(p.done),
                fmt_bytes(p.total)
            ),
            &theme::T_BODY,
            theme::INK,
        );
        text::centered(
            ui,
            line(146.0),
            "Số liệu hiện ra khi đọc xong.",
            &theme::T_BODY,
            theme::INK,
        );
        let frac = (p.done as f32 / p.total as f32).clamp(0.0, 1.0);
        let track = Rect::from_min_size(
            egui::pos2(inner.min.x, inner.min.y + 192.0),
            egui::vec2(w, meter::HEIGHT + 4.0),
        );
        meter::draw(ui, track, frac, theme::LAVENDER, 1.0);
        text::left(
            ui,
            egui::pos2(inner.min.x, inner.min.y + 222.0),
            &format!("{:.0}%", frac * 100.0),
            &theme::T_BODY_SM,
            theme::INK,
        );
        let eta = eta_text(p);
        let ew = text::width(ui, &eta, &theme::T_BODY_SM);
        text::left(
            ui,
            egui::pos2(inner.max.x - ew, inner.min.y + 222.0),
            &eta,
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
        text::centered(
            ui,
            line(256.0),
            "Lần sau app dùng chỉ mục đã lưu nên mở nhanh hơn.",
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
    });
}

/// A disc with a lavender arc that turns once a second (still under reduced motion).
fn spinner(ui: &egui::Ui, center: egui::Pos2, elapsed: f32) {
    let still = crate::widgets::motion::reduced(ui.ctx());
    let r = 25.0;
    let p = ui.painter();
    p.circle(center, r, theme::BG_SURFACE, theme::ink_stroke(3.0));
    let start = if still {
        -std::f32::consts::FRAC_PI_2
    } else {
        elapsed * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2
    };
    let arc: Vec<egui::Pos2> = (0..=12)
        .map(|k| {
            let a = start + k as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
            center + egui::vec2(a.cos(), a.sin()) * r
        })
        .collect();
    p.add(egui::Shape::line(
        arc.clone(),
        egui::Stroke::new(11.0, theme::INK),
    ));
    p.add(egui::Shape::line(
        arc,
        egui::Stroke::new(5.0, theme::LAVENDER),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{Data, Route};

    /// A state that reads the transcripts under `projects`, with the startup read on.
    fn state_over(projects: &Path) -> State {
        let data = Data {
            projects: Some(projects.to_path_buf()),
            index: None,
            no_index: true,
            sample: None,
        };
        let mut st = State::new(Route::Usage, data, projects.to_path_buf());
        st.startup_read = true;
        st
    }

    #[test]
    fn bytes_and_time_left_are_worded_for_a_person() {
        assert_eq!(fmt_bytes(812 << 20), "812 MB");
        assert_eq!(fmt_bytes(7 << 30), "7.0 GB");
        let p = |done, total, elapsed| Progress {
            done,
            total,
            elapsed,
            force_popup: false,
        };
        assert_eq!(eta_text(&p(0, 100, 5.0)), "đang tính thời gian");
        assert_eq!(eta_text(&p(50, 100, 0.5)), "đang tính thời gian");
        assert_eq!(eta_text(&p(25, 100, 10.0)), "còn khoảng 30 giây");
        assert_eq!(eta_text(&p(10, 100, 60.0)), "còn khoảng 9 phút");
    }

    #[test]
    fn the_screens_wait_for_the_first_read_then_start_from_its_index() {
        let d = tempfile::tempdir().unwrap();
        let proj = d.path().join("-p");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::write(
            proj.join("s1.jsonl"),
            r#"{"type":"assistant","sessionId":"s1","timestamp":"2026-12-13T10:00:00Z","message":{"id":"a","model":"m","content":[],"usage":{"output_tokens":5}}}"#.to_string() + "\n",
        )
        .unwrap();
        let st = state_over(d.path());
        let ctx = Context::default();
        // the first call starts the read: it answers with progress or, if the thread was quick, None
        let mut waited = gate(&ctx, &st);
        let until = Instant::now() + std::time::Duration::from_secs(10);
        while waited.is_some() && Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(10));
            waited = gate(&ctx, &st);
        }
        assert_eq!(waited, None, "the read ended");
        let warm = warm_index(d.path()).expect("the read left its index");
        assert_eq!(warm.files.len(), 1);
        // another folder gets nothing from it
        let other = tempfile::tempdir().unwrap();
        assert!(warm_index(other.path()).is_none());
    }

    #[test]
    fn a_window_that_does_not_use_the_startup_read_is_never_held_back() {
        let d = tempfile::tempdir().unwrap();
        let mut st = state_over(d.path());
        st.startup_read = false;
        assert_eq!(gate(&Context::default(), &st), None);
    }
}
