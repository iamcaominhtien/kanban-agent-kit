//! The real data of the Start context screen: the run store `kanban-kit usage context` writes
//! (`<home>/.claude/kanban-kit/start-context-runs.json`), folded into the `Data` the screen draws,
//! and the two things the screen writes there: a new run and the limit. Under `--sample` nothing
//! is read or written: the controls change a copy of the sample that lives in the egui memory.

use crate::sample::context::{Data, Piece, Run};
use crate::state::State;
use crate::store;
use egui::Ui;
use std::sync::{Arc, Mutex};

/// How long a read of the store is used before the file is read again.
pub const REFRESH_SECONDS: f64 = 2.0;

/// The data of a run store (`RunStore.limit` is never 0: `set_limit` refuses it).
pub fn from_store(s: &kit_usage::runs::RunStore) -> Data {
    Data {
        runs: s
            .runs
            .iter()
            .map(|r| Run {
                id: r.id,
                at: r.at.clone(),
                label: r.label.clone(),
                tokens: r.tokens,
                pieces: r
                    .pieces
                    .iter()
                    .map(|p| Piece {
                        kind: p.kind.clone(),
                        name: p.name.clone(),
                        tokens: p.tokens,
                    })
                    .collect(),
            })
            .collect(),
        limit: s.limit.max(1),
        note: None,
    }
}

/// Reads the store in `dir`. A missing file is an empty store; a file that cannot be read says so
/// in `note`. Nothing is written (`RunStore::load` would keep a `.bad` copy).
pub fn read(dir: Option<&std::path::Path>) -> Data {
    let Some(dir) = dir else {
        return Data {
            limit: kit_usage::runs::DEFAULT_LIMIT,
            note: Some("Không tìm thấy thư mục home để đọc các run đã lưu.".into()),
            ..Default::default()
        };
    };
    let path = store::runs_path(dir);
    match std::fs::read(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Data {
            limit: kit_usage::runs::DEFAULT_LIMIT,
            ..Default::default()
        },
        Err(e) => Data {
            limit: kit_usage::runs::DEFAULT_LIMIT,
            note: Some(format!(
                "Không đọc được {} ({e}). Kiểm tra quyền của file rồi mở lại.",
                path.display()
            )),
            ..Default::default()
        },
        Ok(b) => match serde_json::from_slice::<kit_usage::runs::RunStore>(&b) {
            Ok(s) => from_store(&s),
            Err(_) => Data {
                limit: kit_usage::runs::DEFAULT_LIMIT,
                note: Some(format!(
                    "{} không đúng định dạng. Xóa file hoặc chạy `kanban-kit usage context --save TÊN` để tạo lại.",
                    path.display()
                )),
                ..Default::default()
            },
        },
    }
}

/// The last read of the store and the time it was made.
#[derive(Clone)]
struct Live {
    /// The folder that was read.
    dir: Option<std::path::PathBuf>,
    /// What the read gave.
    data: Arc<Data>,
    /// The time of the read, from the egui input clock.
    at: f64,
}

/// The cache of the real read, shared by the frames.
#[derive(Clone)]
struct Slot(Arc<Mutex<Option<Live>>>);

/// The egui id of the cache.
fn slot_id() -> egui::Id {
    egui::Id::unique("context-live")
}

/// The egui id of the sample copy the controls change.
fn sample_id() -> egui::Id {
    egui::Id::unique("context-sample")
}

/// The data of this frame: the sample copy under `--sample`, else the store, read again every
/// `REFRESH_SECONDS` and after each write.
pub fn data_for(ui: &Ui, st: &State) -> Arc<Data> {
    let ctx = ui.ctx();
    if let Some(s) = &st.data.sample {
        let d: Data = ctx
            .data_mut(|m| m.get_temp::<Data>(sample_id()))
            .unwrap_or_else(|| s.context.clone());
        return Arc::new(d);
    }
    let dir = st.kit_dir();
    let slot = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(slot_id(), || Slot(Arc::new(Mutex::new(None))))
            .clone()
    });
    let now = ui.input(|i| i.time);
    let mut live = slot.0.lock().unwrap_or_else(|p| p.into_inner());
    let stale = live
        .as_ref()
        .is_none_or(|l| l.dir != dir || now - l.at >= REFRESH_SECONDS);
    if stale {
        *live = Some(Live {
            data: Arc::new(read(dir.as_deref())),
            dir,
            at: now,
        });
    }
    live.as_ref().expect("just filled").data.clone()
}

/// Makes the next frame read the store again.
fn invalidate(ctx: &egui::Context) {
    let slot: Option<Slot> = ctx.data_mut(|d| d.get_temp(slot_id()));
    if let Some(s) = slot {
        *s.0.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }
}

/// What a limit field says as a number: `25000`, `25,000`, `25 000`, `25k` or `27.5k`.
pub fn parse_limit(s: &str) -> Result<u64, String> {
    let t: String = s
        .trim()
        .chars()
        .filter(|c| !matches!(c, ',' | ' ' | '_'))
        .collect::<String>()
        .to_lowercase();
    let t = t.strip_suffix("tokens").unwrap_or(&t);
    let k = t.ends_with('k');
    if !k && (t.contains('.') || t.contains('e')) {
        return Err("Nhập số token, ví dụ 25000 hoặc 25k. Chưa đổi gì.".into());
    }
    let (num, mul) = match t.strip_suffix('k') {
        Some(n) => (n, 1_000.0),
        None => (t, 1.0),
    };
    let v: f64 = num
        .parse()
        .map_err(|_| "Nhập số token, ví dụ 25000 hoặc 25k. Chưa đổi gì.".to_string())?;
    if !v.is_finite() || v < 0.0 || v * mul > 1.0e12 {
        return Err("Nhập số token, ví dụ 25000 hoặc 25k. Chưa đổi gì.".into());
    }
    Ok((v * mul).round() as u64)
}

/// Sets the limit: in the run store of the CLI, or in the sample copy under `--sample`. 0 is
/// refused with a sentence, and nothing changes.
pub fn set_limit(ui: &Ui, st: &State, d: &Data, text: &str) -> Result<String, String> {
    let limit = parse_limit(text)?;
    if limit == 0 {
        return Err("Giới hạn phải lớn hơn 0 token. Chưa đổi gì.".into());
    }
    let ctx = ui.ctx();
    if limit == d.limit {
        // leaving the field with the same value writes nothing
        return Ok(format!(
            "Giới hạn vẫn là {} tokens.",
            super::fmt_exact(limit)
        ));
    }
    if st.is_sample() {
        let mut n = d.clone();
        n.limit = limit;
        ctx.data_mut(|m| m.insert_temp(sample_id(), n));
    } else {
        let dir = st
            .kit_dir()
            .ok_or("Không tìm thấy thư mục home. Chưa đổi gì.")?;
        store::set_limit(&dir, limit)?;
        invalidate(ctx);
    }
    Ok(format!("Giới hạn mới: {} tokens.", super::fmt_exact(limit)))
}

/// Stores the start context of this project as a new run: `kanban-kit usage context --save`
/// with the same numbers (the enabled items as pieces; no prompt text). Under `--sample` the
/// newest sample run is copied.
pub fn save_run(ui: &Ui, st: &State, d: &Data) -> Result<(String, u32), String> {
    let ctx = ui.ctx();
    let id = d.runs.iter().map(|r| r.id).max().unwrap_or(0) + 1;
    let label = format!("Run {id}");
    if st.is_sample() {
        let mut n = d.clone();
        let mut r = n
            .runs
            .last()
            .cloned()
            .ok_or("Không có run mẫu để sao chép.")?;
        r.id = id;
        r.label = label.clone();
        r.at = "2026-12-14T09:00:00Z".into();
        n.runs.push(r);
        ctx.data_mut(|m| m.insert_temp(sample_id(), n));
        return Ok((format!("Đã lưu {label} (dữ liệu mẫu, không ghi file)."), id));
    }
    let dir = st
        .kit_dir()
        .ok_or("Không tìm thấy thư mục home. Chưa lưu gì.")?;
    let home = st
        .home
        .clone()
        .or_else(kit_core::paths::home_dir)
        .ok_or("Không tìm thấy thư mục home. Chưa lưu gì.")?;
    let engine = kit_core::plan::Engine::new(kit_core::paths::Env::with_harness(
        home,
        &st.project_dir,
        st.harness,
    ));
    let r =
        kit_core::context::report(&engine, kit_core::Scope::Project, &[], None).map_err(|e| {
            format!(
                "Không đo được start context của dự án ({e}). Kiểm tra file cấu hình rồi thử lại."
            )
        })?;
    let pieces = r
        .pieces
        .iter()
        .filter(|p| p.enabled)
        .map(|p| kit_usage::runs::Piece {
            kind: p.kind.clone(),
            name: p.name.clone(),
            tokens: p.tokens,
        })
        .collect();
    let path = store::runs_path(&dir);
    let mut s = kit_usage::runs::RunStore::load(&path);
    let id = s.add(
        &crate::screens::usage::now_iso(),
        &format!("Run {}", s.runs.iter().map(|r| r.id).max().unwrap_or(0) + 1),
        r.now.tokens,
        &r.method,
        pieces,
    );
    s.save(&path)
        .map_err(|e| format!("Không ghi được {}: {e}", path.display()))?;
    invalidate(ctx);
    Ok((
        format!(
            "Đã lưu Run {id} ({} tokens).",
            super::fmt_exact(r.now.tokens)
        ),
        id,
    ))
}
