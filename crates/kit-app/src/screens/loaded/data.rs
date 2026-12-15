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

fn limit_file() -> Option<std::path::PathBuf> {
    kit_core::paths::home_dir().map(|h| h.join(".claude/kanban-kit/start-context-runs.json"))
}

/// Read everything once. A folder or a configuration that cannot be read gives an empty `Data`
/// with a sentence in `note`.
pub fn read(loader: &mut Loader, project_dir: &std::path::Path) -> Data {
    let usage = loader.load();
    if let Some(n) = usage.note {
        return Data {
            note: Some(n),
            limit: kit_usage::runs::DEFAULT_LIMIT,
            ..Default::default()
        };
    }
    let limit = limit_file().map_or(kit_usage::runs::DEFAULT_LIMIT, |p| {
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
    let engine = kit_core::plan::Engine::new(kit_core::paths::Env::new(home, project_dir));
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

type Key = (
    Option<std::path::PathBuf>,
    Option<std::path::PathBuf>,
    bool,
    std::path::PathBuf,
);

struct Live {
    key: Key,
    loader: Loader,
    data: Arc<Data>,
    at: f64,
}

#[derive(Clone)]
struct Slot(Arc<Mutex<Option<Live>>>);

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
