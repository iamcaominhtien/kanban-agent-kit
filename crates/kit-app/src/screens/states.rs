//! The States screen (board `States`): the 12 states the app shows instead of a blank or a zero,
//! as 12 cards in a grid of four columns. One drawing path: `draw` takes the 12 `Spec`s; `--sample`
//! builds them from the board's words, real data from this machine (the loading card reads the
//! sizes of the transcript files and fills while a thread reads them). Geometry is the board's
//! (`design/spec/States.md`): padding 24, cards 277 x 184.66, 16 apart.

use crate::state::{Route, State};
use crate::theme;
use crate::widgets::statecard::{self, Kind, Spec};
use crate::widgets::{header, text};
use egui::{Context, Id, Pos2, Rect, Ui};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Page padding of the content area.
const PAD: f32 = 24.0;
/// Gap between the cards.
const GAP: f32 = 16.0;
/// Cards in a row.
const COLUMNS: usize = 4;
/// The subtitle under the title.
const SUBTITLE: &str = "12 trạng thái hệ thống và trạng thái biên";

/// How far the thread that reads the transcripts is, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scan {
    /// Bytes read so far.
    pub done: u64,
    /// Bytes of every transcript file under the projects folder.
    pub total: u64,
    /// Whether the thread has finished.
    pub finished: bool,
}

/// Every `*.jsonl` file under `dir`, at most five folders deep.
fn transcripts(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth < 5 {
                transcripts(&p, depth + 1, out);
            }
        } else if p.extension().is_some_and(|x| x == "jsonl") {
            out.push(p);
        }
    }
}

/// Read every transcript under `root` in chunks, updating `scan` as the bytes go by: the same
/// bytes an index scan reads, so the share is the real one.
fn run_scan(root: &Path, scan: &Mutex<Scan>, ctx: &Context) {
    use std::io::Read;
    let mut files = Vec::new();
    transcripts(root, 0, &mut files);
    let sizes: Vec<u64> = files
        .iter()
        .map(|f| std::fs::metadata(f).map(|m| m.len()).unwrap_or(0))
        .collect();
    scan.lock().unwrap_or_else(|e| e.into_inner()).total = sizes.iter().sum();
    ctx.request_repaint();
    let mut buf = vec![0u8; 64 * 1024];
    for f in &files {
        let Ok(mut file) = std::fs::File::open(f) else {
            continue;
        };
        while let Ok(n) = file.read(&mut buf) {
            if n == 0 {
                break;
            }
            scan.lock().unwrap_or_else(|e| e.into_inner()).done += n as u64;
            ctx.request_repaint();
        }
    }
    let mut s = scan.lock().unwrap_or_else(|e| e.into_inner());
    s.finished = true;
    // a file that grew or shrank while it was read must not leave the share above 100%
    s.done = s.done.min(s.total);
    ctx.request_repaint();
}

/// The projects folder the app reads: `--projects`, else the active harness's default folder.
fn projects_dir(st: &State) -> Option<PathBuf> {
    st.data.projects.clone().or_else(|| {
        st.home
            .clone()
            .or_else(kit_core::paths::home_dir)
            .map(|h| st.default_projects_dir(&h))
    })
}

/// The scan of `root` for this window: started on the first frame, kept after.
pub fn scan_of(ctx: &Context, root: &Path) -> Scan {
    let id = Id::unique(("states-scan", root.to_path_buf()));
    let shared: Arc<Mutex<Scan>> = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(id, || {
            let s = Arc::new(Mutex::new(Scan::default()));
            let (s2, root, ctx) = (s.clone(), root.to_path_buf(), ctx.clone());
            std::thread::spawn(move || run_scan(&root, &s2, &ctx));
            s
        })
        .clone()
    });
    let s = *shared.lock().unwrap_or_else(|e| e.into_inner());
    s
}

/// The 12 cards of this frame: the board's under `--sample`, else the board's words with the
/// loading card's numbers from the scan of the projects folder.
fn specs_for(ctx: &Context, st: &State) -> Vec<Spec> {
    if let Some(s) = &st.data.sample {
        return s.states.cards.clone();
    }
    let scan = projects_dir(st).map(|r| scan_of(ctx, &r));
    Kind::ALL
        .into_iter()
        .map(|k| match (k, scan) {
            (Kind::Loading, Some(s)) => Spec::loading(s.done, s.total),
            _ => Spec::board(k),
        })
        .collect()
}

/// What a click on a card's button does.
fn act(ctx: &Context, st: &mut State, kind: Kind) {
    match kind {
        Kind::LogUnreadable => super::sessions::set_loaded(ctx, None),
        Kind::FilterHidesAll => {
            st.filters.sessions_chips = vec![true, false, false];
            st.filters.project = None;
            st.filters.show_sandbox = true;
        }
        Kind::AiOff => st.go(Route::Settings),
        _ => {}
    }
}

/// Draw the screen for `specs` in `content`; returns the card whose button was clicked.
pub fn draw(ui: &mut Ui, specs: &[Spec], content: Rect) -> Option<Kind> {
    let x0 = content.min.x + PAD;
    header::draw(
        ui,
        Pos2::new(x0, content.min.y + 24.0),
        Route::States.title(),
        None,
    );
    text::left(
        ui,
        Pos2::new(x0, content.min.y + 64.0),
        SUBTITLE,
        &theme::T_BODY,
        theme::INK,
    );
    let mut clicked = None;
    for (i, spec) in specs.iter().enumerate() {
        let (col, row) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
        let r = Rect::from_min_size(
            Pos2::new(
                x0 + col * (statecard::WIDTH + GAP),
                content.min.y + 104.0 + row * (statecard::HEIGHT + GAP),
            ),
            egui::vec2(statecard::WIDTH, statecard::HEIGHT),
        );
        if statecard::draw(ui, i, r, spec) {
            clicked = Some(spec.kind);
        }
    }
    clicked
}

/// Draws the States screen for the state.
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    let ctx = ui.ctx().clone();
    let specs = specs_for(&ctx, st);
    if let Some(k) = draw(ui, &specs, content) {
        act(&ctx, st, k);
    }
}
