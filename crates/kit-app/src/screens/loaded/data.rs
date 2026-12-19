//! The real data of the loaded screen: the same rows `kanban-kit usage loaded` prints, folded into
//! the `Data` the screen draws. Nothing is written here; the transcripts are read through the usage
//! loader (its index stays in memory) and the configuration through `kit-core`.

use crate::sample::loaded::{Data, Row};
use crate::screens::usage::{now_iso, Loader, Source};
use crate::state::State;
use kit_usage::index::Index;
use std::sync::{Arc, Mutex};

/// How long the numbers on screen are used before the folders are read again.
pub const REFRESH_SECONDS: f64 = 60.0;

/// The rows of `loaded_vs_used` as the screen shows them. With no session read there is nothing
/// to compare against: every item would look unused, so the rows stay empty.
pub fn from_parts(
    items: &[kit_core::Item],
    idx: &Index,
    start_tokens: Option<u64>,
    limit: u64,
    running: bool,
) -> Data {
    let rows = kit_usage::loaded::loaded_vs_used(items, idx);
    if rows.first().is_none_or(|r| r.sessions_read == 0) {
        return Data {
            rows: Vec::new(),
            note: None,
            start_tokens,
            limit,
            running,
        };
    }
    let rows = rows
        .into_iter()
        .map(|r| Row {
            tokens: (r.est_tokens > 0).then_some(r.est_tokens),
            kind: r.kind.to_string(),
            name: r.name,
            scope: r.scope,
            used: r.used,
            sessions: r.sessions_read,
            ambiguous: r.ambiguous,
            controllable: r.controllable,
        })
        .collect();
    Data {
        rows,
        note: None,
        start_tokens,
        limit,
        running,
    }
}

/// Whether a session of this project is running now (its last record is young).
pub fn running_in(idx: &Index, project_dir: &std::path::Path) -> bool {
    let here = project_dir
        .canonicalize()
        .unwrap_or_else(|_| project_dir.to_path_buf())
        .to_string_lossy()
        .into_owned();
    kit_usage::report::sessions(idx, &now_iso(), 120)
        .into_iter()
        .any(|r| {
            r.running
                && r.cwd.as_deref().is_some_and(|c| {
                    c == here
                        || std::path::Path::new(c)
                            .canonicalize()
                            .is_ok_and(|p| p.to_string_lossy() == here)
                })
        })
}

/// The start context of the newest session that recorded one (what the Overview shows too).
pub fn start_tokens(idx: &Index) -> Option<u64> {
    kit_usage::report::sessions(idx, &now_iso(), 120)
        .into_iter()
        .filter(|r| !r.sandbox)
        .find_map(|r| r.start_tokens)
}

/// Read everything once for Claude Code.
pub fn read(loader: &mut Loader, project_dir: &std::path::Path) -> Data {
    read_for(loader, project_dir, kit_core::Harness::Claude)
}

/// Read everything once for `harness`. A folder or configuration that cannot be read gives an empty `Data` with a note.
pub fn read_for(
    loader: &mut Loader,
    project_dir: &std::path::Path,
    harness: kit_core::Harness,
) -> Data {
    let usage = loader.load();
    if let Some(n) = usage.note {
        return Data {
            note: Some(n),
            limit: kit_usage::runs::DEFAULT_LIMIT,
            ..Default::default()
        };
    }
    let limit = kit_core::paths::home_dir()
        .map(|h| crate::store::dir_of_for(&h, harness).join("start-context-runs.json"))
        .map_or(kit_usage::runs::DEFAULT_LIMIT, |p| {
            kit_usage::runs::RunStore::load(&p).limit
        });
    let Some(idx) = loader.index() else {
        return Data {
            limit,
            ..Default::default()
        };
    };
    let Some(home) = kit_core::paths::home_dir() else {
        return Data {
            limit,
            ..Default::default()
        };
    };
    let engine = kit_core::plan::Engine::new(kit_core::paths::Env::with_harness(
        home,
        project_dir,
        harness,
    ));
    match engine.items(kit_core::Scope::Project) {
        Ok(items) => from_parts(
            &items,
            idx,
            start_tokens(idx),
            limit,
            running_in(idx, project_dir),
        ),
        Err(e) => Data {
            note: Some(format!(
                "Không đọc được cấu hình của dự án ({e}). Kiểm tra file cấu hình rồi mở lại."
            )),
            limit,
            ..Default::default()
        },
    }
}

/// What a read depends on: the projects and index folders, no_index and the project folder.
type Key = (
    Option<std::path::PathBuf>,
    Option<std::path::PathBuf>,
    bool,
    std::path::PathBuf,
);

/// The last read of the folders, with the loader that keeps the transcript index in memory.
struct Live {
    /// The inputs the read was made with; a change of them forces a new read.
    key: Key,
    /// The loader of the read, kept so that the index is not built again on each read.
    loader: Loader,
    /// The rows and figures that the screen drew from the read.
    data: Arc<Data>,
    /// The time of the read in seconds, from the egui input clock.
    at: f64,
}

/// The cache of the screen in the egui memory, shared by every frame.
#[derive(Clone)]
struct Slot(Arc<Mutex<Option<Live>>>);

/// The egui id under which the cache of the screen is found in each frame.
fn slot_id() -> egui::Id {
    egui::Id::unique("loaded-live")
}

/// The data of this frame: the sample under `--sample`, else the real folders, read at the first
/// frame and again after `REFRESH_SECONDS`.
pub fn data_for(ui: &egui::Ui, st: &State) -> Arc<Data> {
    if let Some(s) = &st.data.sample {
        return Arc::new(s.loaded.clone());
    }
    let key: Key = (
        st.data.projects.clone(),
        st.data.index.clone(),
        st.data.no_index,
        st.project_dir.clone(),
    );
    let ctx = ui.ctx();
    let slot = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(slot_id(), || Slot(Arc::new(Mutex::new(None))))
            .clone()
    });
    let now = ui.input(|i| i.time);
    let mut live = slot.0.lock().unwrap_or_else(|p| p.into_inner());
    let stale = live
        .as_ref()
        .is_none_or(|l| l.key != key || now - l.at >= REFRESH_SECONDS);
    if stale {
        let mut loader = match live.take().filter(|l| l.key == key) {
            Some(l) => l.loader,
            None => Loader::new(Source {
                projects: key.0.clone(),
                index: key.1.clone(),
                no_index: key.2,
                include_sandbox: false,
            }),
        };
        let data = Arc::new(read(&mut loader, &st.project_dir));
        // the list was read again: what was turned off is no longer in it
        crate::screens::turnoff::forget_offs(ctx);
        *live = Some(Live {
            key,
            loader,
            data,
            at: now,
        });
    }
    live.as_ref().expect("just filled").data.clone()
}
