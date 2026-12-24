//! The real data of the usage screen: the same totals `kanban-kit usage report` prints, folded
//! into the `Data` the screen draws. The index is read, refreshed in memory and never saved here:
//! the app writes nothing under `~/.claude`.

use crate::sample::usage::{Data, Day, Family, Row};
use kit_usage::index::{Index, INDEX_VERSION};
use kit_usage::report;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// A session whose last record is this young is running (build decision 8).
pub const RUNNING_WINDOW_S: i64 = 120;
/// Number of days in the chart.
const DAYS: usize = 7;

/// Where the numbers come from: the command-line flags of `state::Data`.
#[derive(Clone)]
pub struct Source {
    /// The projects folder; None means the default under the home folder.
    pub projects: Option<PathBuf>,
    /// The index file kept for the folder; None means the default one.
    pub index: Option<PathBuf>,
    /// When true, no saved index is read; the transcripts are read again.
    pub no_index: bool,
    /// Whether the sessions of the sandbox folder count in the numbers.
    pub include_sandbox: bool,
}

/// `now` as `YYYY-MM-DDTHH:MM:SSZ` (the clock is a parameter of everything below, so a test passes
/// its own).
pub fn now_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    iso_of(secs)
}

/// The `YYYY-MM-DDTHH:MM:SSZ` UTC text of `secs` seconds since 1970.
pub fn iso_of(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // days since 1970-01-01 to a civil date (H. Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Days since 1970-01-01 of YYYY-MM-DD; None when a part is missing or month/day is out of range.
fn civil_days(date: &str) -> Option<i64> {
    let mut p = date.split('-');
    let y: i64 = p.next()?.parse().ok()?;
    let m: i64 = p.next()?.parse().ok()?;
    let d: i64 = p.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Seconds since 1970 of a `YYYY-MM-DDTHH:MM:SS` UTC timestamp (a fraction and the `Z` are ignored).
pub fn epoch_of(iso: &str) -> Option<i64> {
    let (date, time) = iso.split_once('T')?;
    let mut t = time.trim_end_matches('Z').split(':');
    let h: i64 = t.next()?.parse().ok()?;
    let m: i64 = t.next()?.parse().ok()?;
    let sec: i64 = t.next()?.split('.').next()?.parse().ok()?;
    Some(civil_days(date)? * 86_400 + h * 3600 + m * 60 + sec)
}

/// `YYYY-MM-DD` of a day count since 1970-01-01.
fn date_of(days: i64) -> String {
    iso_of(days * 86_400)[..10].to_string()
}

/// The board's weekday label: T2 (Monday) .. T7 (Saturday), CN (Sunday).
pub fn weekday_label(date: &str) -> String {
    match civil_days(date).map(|d| (d + 3).rem_euclid(7)) {
        // 1970-01-01 was a Thursday: (days + 3) mod 7 is 0 for Monday
        Some(0) => "T2",
        Some(1) => "T3",
        Some(2) => "T4",
        Some(3) => "T5",
        Some(4) => "T6",
        Some(5) => "T7",
        Some(6) => "CN",
        _ => "?",
    }
    .to_string()
}

/// The note shown when a sessions folder cannot be read, with the error kind.
fn io_text(e: &std::io::Error) -> String {
    format!("Không đọc được thư mục phiên ({})", e.kind())
}

/// The index file `kanban-kit usage` keeps for a projects folder (the same names the CLI uses, so
/// the app and the CLI read the same history).
pub fn default_index_path(root: &std::path::Path) -> Option<PathBuf> {
    let home = kit_core::paths::home_dir()?;
    let default_root = home.join(".claude/projects");
    let key = Index::root_key(root);
    Some(if key == Index::root_key(&default_root) {
        home.join(".claude/kanban-kit/usage-index.json")
    } else {
        let h = key.bytes().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ b as u64).wrapping_mul(0x100000001b3)
        });
        home.join(format!(".claude/kanban-kit/usage-index-{h:016x}.json"))
    })
}

/// Read the transcripts into an index, in memory. A saved index is read when it is sound (the
/// history of transcripts Claude Code has deleted), never written and never moved aside: an
/// unreadable one is left alone and the transcripts are read afresh.
fn projects_root(src: &Source) -> Option<PathBuf> {
    src.projects
        .clone()
        .or_else(|| kit_core::paths::home_dir().map(|h| h.join(".claude").join("projects")))
}

/// Opens the saved index of `src` and refreshes it; an error sentence when that fails.
pub fn open_index(src: &Source) -> Result<Index, String> {
    open_index_with(src, None)
}

/// `open_index` that reports its progress. Without a `progress`, the index the first read of the
/// window built (`startup::warm_index`) is taken when there is one, and only new bytes are read.
pub fn open_index_with(
    src: &Source,
    progress: Option<&kit_usage::index::RefreshProgress>,
) -> Result<Index, String> {
    let Some(root) = projects_root(src) else {
        return Ok(Index::default());
    };
    let fresh = || Index {
        version: INDEX_VERSION,
        ..Default::default()
    };
    let mut idx = fresh();
    if progress.is_none() {
        if let Some(mut warm) = crate::startup::warm_index(&root) {
            warm.refresh(&root).map_err(|e| io_text(&e))?;
            return Ok(warm);
        }
    }
    if !src.no_index {
        if let Some(path) = src.index.clone().or_else(|| default_index_path(&root)) {
            match kit_usage::index::inspect(&path) {
                // parsed here, never through `Index::load`: that one writes a `.bad` copy when the
                // file changes under it, and this screen writes nothing
                kit_usage::index::IndexFile::Ok => {
                    if let Some(i) = std::fs::read(&path)
                        .ok()
                        .and_then(|b| serde_json::from_slice::<Index>(&b).ok())
                        .filter(|i| i.version == INDEX_VERSION)
                    {
                        idx = i;
                    }
                }
                kit_usage::index::IndexFile::Newer(v) => {
                    return Err(format!(
                        "Chỉ mục đã lưu do bản kanban-kit mới hơn tạo (định dạng {v}). Cập nhật kanban-kit, hoặc chạy với --no-index."
                    ));
                }
                _ => {}
            }
        }
    }
    if !idx.files.is_empty() && !idx.root.is_empty() && idx.root != Index::root_key(&root) {
        return Err(
            "Chỉ mục đã lưu thuộc một thư mục phiên khác. Dùng --projects với thư mục đó, hoặc --no-index."
                .to_string(),
        );
    }
    if let Err(e) = std::fs::read_dir(&root) {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            return Err(
                "Không có quyền đọc thư mục phiên. Cấp quyền đọc (chmod u+rx) rồi mở lại."
                    .to_string(),
            );
        }
    }
    if !root.exists() {
        // nothing to read: the history an index kept (if it names this folder) still counts
        return Ok(idx);
    }
    idx.refresh_with(&root, progress).map_err(|e| io_text(&e))?;
    Ok(idx)
}

#[doc(hidden)]
/// Set by a test: the next `Loader::load` of this projects folder panics (a folder, so tests that
/// run side by side do not trip each other).
pub static PANIC_ON: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Reads the transcripts once, then only what changed since (a second `load` refreshes the same
/// index in memory). A folder that cannot be read gives an empty `Data` with a sentence in `note`.
pub struct Loader {
    /// The source of the numbers; `set_sandbox` changes its sandbox filter.
    src: Source,
    /// The index read so far; None until a load has opened one.
    idx: Option<Index>,
    /// The project the numbers are narrowed to; None counts every project.
    project: Option<String>,
}

impl Loader {
    /// A loader that has read nothing yet.
    pub fn new(src: Source) -> Self {
        Self {
            src,
            idx: None,
            project: None,
        }
    }

    /// Change the sandbox filter; `rebuild` then shows the other numbers without reading again.
    pub fn set_sandbox(&mut self, include: bool) {
        self.src.include_sandbox = include;
    }

    /// Narrow the numbers to one project (None: all); `rebuild` then shows them without reading again.
    pub fn set_project(&mut self, project: Option<String>) {
        self.project = project;
    }

    /// The index read so far (None before the first `load`): other screens that need the same
    /// history read it from here instead of reading the transcripts again.
    pub fn index(&self) -> Option<&Index> {
        self.idx.as_ref()
    }

    /// The numbers of the index already read, with the current filter (None before the first read).
    pub fn rebuild(&self) -> Option<Data> {
        self.idx.as_ref().map(|idx| {
            from_index_for(
                idx,
                &now_iso(),
                self.src.include_sandbox,
                self.project.as_deref(),
            )
        })
    }

    /// Reads the transcripts, or only what changed, and gives the numbers or a note.
    pub fn load(&mut self) -> Data {
        // a test makes the next read panic, to see that the screen survives a failing refresh
        let trip = PANIC_ON.lock().is_ok_and(|mut p| {
            let hit = p.is_some() && *p == self.src.projects;
            if hit {
                *p = None;
            }
            hit
        });
        if trip {
            panic!("the test asked this read to fail");
        }
        let note = |n: String| Data {
            note: Some(n),
            ..Default::default()
        };
        match self.idx.as_mut() {
            Some(idx) => {
                if let Some(root) = projects_root(&self.src).filter(|r| r.exists()) {
                    if let Err(e) = idx.refresh(&root) {
                        return note(io_text(&e));
                    }
                }
            }
            None => match open_index(&self.src) {
                Ok(idx) => self.idx = Some(idx),
                Err(n) => return note(n),
            },
        }
        let idx = self.idx.as_ref().expect("the index was just opened");
        from_index_for(
            idx,
            &now_iso(),
            self.src.include_sandbox,
            self.project.as_deref(),
        )
    }
}

/// Real data from the folder named by `src`, read once.
pub fn load(src: &Source) -> Data {
    Loader::new(src.clone()).load()
}

/// Sorts the rows by tokens, the largest first, then by name.
fn sort_rows(rows: &mut [Row]) {
    rows.sort_by(|a, b| b.tokens.cmp(&a.tokens).then(a.name.cmp(&b.name)));
}

/// True when `project` names the project of a session: its shown name, its folder under
/// `projects/` or its repository (what the Sessions filter accepts).
fn is_project(project: &str, cwd: Option<&str>, project_dir: &str) -> bool {
    use crate::screens::sessions::{project_name, repo_key};
    project_name(cwd, project_dir) == project
        || project_dir == project
        || repo_key(cwd, project_dir) == project
}

/// The index narrowed to one project: its main sessions and their subagents. A subagent file
/// has no folder of its own, so it follows the folders of the matching main sessions.
pub fn narrow_to_project(idx: &Index, project: &str) -> Index {
    let dirs: BTreeSet<String> = idx
        .files
        .values()
        .filter(|e| !e.agg.is_subagent && is_project(project, e.agg.cwd.as_deref(), &e.project_dir))
        .map(|e| e.project_dir.clone())
        .collect();
    Index {
        version: idx.version,
        root: idx.root.clone(),
        files: idx
            .files
            .iter()
            .filter(|(_, e)| dirs.contains(&e.project_dir))
            .map(|(k, e)| (k.clone(), e.clone()))
            .collect(),
    }
}

/// The items of the project filter: every project with tokens, the largest first. Running
/// sessions are left out, as they are from every number.
pub fn project_list(idx: &Index, now_iso: &str, include_sandbox: bool) -> Vec<(String, u64)> {
    use crate::screens::sessions::project_name;
    let mut by: BTreeMap<String, u64> = BTreeMap::new();
    for s in report::sessions(idx, now_iso, RUNNING_WINDOW_S) {
        if s.running || (!include_sandbox && s.sandbox) {
            continue;
        }
        let name = project_name(s.cwd.as_deref(), &s.project_dir);
        *by.entry(name).or_default() += s.tokens.total();
    }
    let mut v: Vec<(String, u64)> = by.into_iter().filter(|(_, t)| *t > 0).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

/// `from_index`, narrowed to one project when `project` is given; the filter items keep every
/// project either way, so the menu does not shrink to the project chosen.
pub fn from_index_for(
    idx: &Index,
    now_iso: &str,
    include_sandbox: bool,
    project: Option<&str>,
) -> Data {
    let Some(p) = project else {
        return from_index(idx, now_iso, include_sandbox);
    };
    let mut d = from_index(&narrow_to_project(idx, p), now_iso, include_sandbox);
    d.projects = project_list(idx, now_iso, include_sandbox);
    d
}

/// Everything the screen shows, from an index at `now_iso`.
pub fn from_index(idx: &Index, now_iso: &str, include_sandbox: bool) -> Data {
    let t = report::totals_at(idx, include_sandbox, now_iso, RUNNING_WINDOW_S);
    let c = report::cost_totals(idx, now_iso, RUNNING_WINDOW_S, include_sandbox);
    let sessions = report::sessions(idx, now_iso, RUNNING_WINDOW_S);
    let mut d = Data::default();

    let mut running: Vec<String> = sessions
        .iter()
        .filter(|s| s.running && (include_sandbox || !s.sandbox))
        .map(|s| s.session_id.chars().take(6).collect())
        .collect();
    running.sort();
    d.running = running;

    // models and agents
    let rows = |tokens: &BTreeMap<String, kit_usage::ModelTotals>,
                cost: &BTreeMap<String, report::GroupCost>| {
        let mut out: Vec<Row> = tokens
            .iter()
            // a model that wrote nothing (`<synthetic>` placeholders) has no row
            .filter(|(_, v)| v.total() > 0)
            .map(|(k, v)| {
                let g = cost.get(k);
                Row {
                    name: k.clone(),
                    tokens: v.total(),
                    cost: g.and_then(|g| g.cost_usd),
                    estimate: g.is_some_and(|g| g.cost_source != "cost-state"),
                }
            })
            .collect();
        sort_rows(&mut out);
        out
    };
    d.models = rows(&t.by_model, &c.by_model);
    d.agents = rows(&t.by_agent, &c.by_agent);
    // sessions whose cost could not be priced at all: the total leaves them out
    d.unpriced_sessions = c.by_project.values().map(|g| g.unpriced).sum();
    d.total_tokens = t.by_model.values().map(|m| m.total()).sum();
    // a project's cost is the sum of its sessions' costs: the total of the screen
    let costs: Vec<f64> = c.by_project.values().filter_map(|g| g.cost_usd).collect();
    d.total_cost = (!costs.is_empty()).then(|| costs.iter().sum());

    // cache
    let mut input = 0u64;
    let mut unsplit = false;
    for m in t.by_model.values() {
        d.cache_read = d.cache_read.saturating_add(m.cache_read);
        d.cache_write = d.cache_write.saturating_add(m.cache_write());
        input = input.saturating_add(m.input);
        unsplit |= m.cache_write_unsplit > 0;
    }
    d.cache_split_recorded = !unsplit;
    let sent = input
        .saturating_add(d.cache_read)
        .saturating_add(d.cache_write);
    d.cache_hit = (sent > 0).then_some(d.cache_read as f64 / sent as f64);

    // days and the saving: per day and model, from the same files `totals_at` reads
    let skip: BTreeSet<&str> = sessions
        .iter()
        .filter(|s| s.running || (!include_sandbox && s.sandbox))
        .map(|s| s.session_id.as_str())
        .collect();
    let mut by_day: BTreeMap<String, [u64; 4]> = BTreeMap::new();
    let mut saved = 0.0;
    let mut priced = false;
    for e in idx.files.values() {
        let sid = if e.agg.is_subagent {
            e.parent_session.as_deref().unwrap_or("")
        } else {
            e.agg.session_id.as_str()
        };
        if skip.contains(sid) {
            continue;
        }
        for (bucket, models) in &e.agg.days {
            let date = kit_usage::transcript::bucket_day_label(bucket);
            if date == "check date" {
                continue;
            }
            for (m, mt) in models {
                by_day.entry(date.clone()).or_default()[Family::of(m).slot()] += mt.total();
                if let Some(p) = report::price_for(m, &date) {
                    saved += mt.cache_read as f64 * (p.input - p.cache_read) / 1_000_000.0;
                    priced = true;
                }
            }
        }
    }
    d.saved_usd = (priced && d.cache_read > 0).then_some(saved);
    d.days = days_window(&by_day, &c.by_day);

    // compactions and effort of the sessions that count
    let counted: Vec<_> = sessions
        .iter()
        .filter(|s| !s.running && (include_sandbox || !s.sandbox))
        .collect();
    d.compactions = (!counted.is_empty()).then(|| counted.iter().map(|s| s.compactions).sum());
    let mut levels: BTreeMap<String, u32> = BTreeMap::new();
    for s in &counted {
        if let Some(e) = s.effort.as_deref().filter(|e| !e.is_empty()) {
            *levels.entry(e.to_string()).or_default() += 1;
        }
    }
    let n: u32 = levels.values().sum();
    if n > 0 {
        let mut v: Vec<(String, u32)> = levels
            .into_iter()
            .map(|(k, c)| (k, (c as f64 * 100.0 / n as f64).round() as u32))
            .collect();
        let rank = |k: &str| {
            ["high", "medium", "low"]
                .iter()
                .position(|x| *x == k)
                .unwrap_or(9)
        };
        v.sort_by(|a, b| rank(&a.0).cmp(&rank(&b.0)).then(a.0.cmp(&b.0)));
        d.effort = v;
    }
    d.projects = project_list(idx, now_iso, include_sandbox);
    d
}

/// The seven days that end at the newest day with data; a day without sessions is an empty bar.
fn days_window(
    by_day: &BTreeMap<String, [u64; 4]>,
    cost: &BTreeMap<String, report::GroupCost>,
) -> Vec<Day> {
    let Some(last) = by_day.keys().next_back().and_then(|k| civil_days(k)) else {
        return Vec::new();
    };
    (0..DAYS as i64)
        .map(|i| {
            let date = date_of(last - (DAYS as i64 - 1) + i);
            Day {
                label: weekday_label(&date),
                tokens: by_day.get(&date).copied().unwrap_or_default(),
                cost: cost.get(&date).and_then(|g| g.cost_usd),
                date,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_and_weekday_follow_the_calendar() {
        assert_eq!(iso_of(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_of(1_797_292_800), "2026-12-15T00:00:00Z");
        assert_eq!(weekday_label("2026-12-14"), "T2");
        assert_eq!(weekday_label("2026-12-13"), "CN");
        assert_eq!(weekday_label("2026-12-08"), "T3");
    }

    #[test]
    fn a_project_filter_narrows_the_numbers_to_that_project_and_the_parts_add_up() {
        let src = Source {
            projects: Some(
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../kit-usage/tests/fixtures/home/.claude/projects"),
            ),
            index: None,
            no_index: true,
            include_sandbox: true,
        };
        let idx = open_index(&src).expect("the fixture folder reads");
        // a clock well after the fixtures: no session is running, so every session counts
        let now = "2030-01-01T00:00:00Z";
        let all = from_index_for(&idx, now, true, None);
        assert!(
            all.projects.len() >= 2,
            "the fixtures have several projects: {:?}",
            all.projects
        );
        let mut sum = 0;
        for (name, tokens) in &all.projects {
            let one = from_index_for(&idx, now, true, Some(name));
            assert_eq!(one.total_tokens, *tokens, "{name}");
            assert_eq!(one.projects, all.projects, "the menu keeps every project");
            assert!(one.total_tokens <= all.total_tokens);
            sum += one.total_tokens;
        }
        assert_eq!(sum, all.total_tokens, "the projects add up to the whole");
        let none = from_index_for(&idx, now, true, Some("no-such-project"));
        assert!(none.is_empty());
        assert_eq!(none.projects, all.projects);
    }

    #[test]
    fn a_week_has_the_boards_seven_labels_in_order() {
        let labels: Vec<String> = (0..7)
            .map(|i| weekday_label(&date_of(civil_days("2026-12-08").unwrap() + i)))
            .collect();
        assert_eq!(labels, ["T3", "T4", "T5", "T6", "T7", "CN", "T2"]);
    }
}
