//! The overview's data from `kit-usage`: the same functions the CLI uses (`usage report`,
//! `usage sessions`, `usage loaded`, `usage context`), folded into the screen's `Data`.
//! The week is the seven days that end on the newest day with usage; "now" is a parameter so a
//! test needs no real time.

use crate::sample::overview::{Agent, Context, Cost, Data, Day, Status, Unused};
use crate::state::State;
use kit_core::timeutil;
use kit_usage::index::Index;
use kit_usage::{report, runs};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Where a real load reads from. The app builds it from the command line (`Sources::from_state`);
/// a test builds one over a temp folder.
#[derive(Clone, Debug, Default)]
pub struct Sources {
    /// Folder of transcripts.
    pub projects: PathBuf,
    /// Where the index is kept; None reads the transcripts and keeps nothing.
    pub index: Option<PathBuf>,
    /// `start-context-runs.json`: its `limit` is the start-context limit (default 25k).
    pub limit_file: Option<PathBuf>,
    /// The loaded items, to count what is loaded and unused; None when they cannot be read.
    pub items: Option<Vec<kit_core::Item>>,
    /// Whether the sessions of the sandbox folder count in the numbers.
    pub include_sandbox: bool,
    /// The project the week is narrowed to; None counts every project.
    pub project: Option<String>,
    /// Seconds since the epoch.
    pub now: i64,
}

/// The saved index file for a projects folder: the well-known name for the default one.
fn default_index_path(
    home: &std::path::Path,
    root: &std::path::Path,
    harness: kit_core::Harness,
) -> PathBuf {
    let default_root = match harness {
        kit_core::Harness::Claude => home.join(".claude/projects"),
        kit_core::Harness::Antigravity => home.join(".gemini/antigravity/brain"),
    };
    let state_dir = crate::store::dir_of_for(home, harness);
    let key = Index::root_key(root);
    if key == Index::root_key(&default_root) {
        state_dir.join("usage-index.json")
    } else {
        let h = key.bytes().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ b as u64).wrapping_mul(0x100000001b3)
        });
        state_dir.join(format!("usage-index-{h:016x}.json"))
    }
}

impl Sources {
    /// The sources the app reads, from its flags and the home folder.
    pub fn from_state(st: &State) -> Sources {
        // without a HOME nothing is read or written under a made-up folder: the CLI stops with an
        // error there, the screen shows the empty state
        let home = st.home.clone().or_else(kit_core::paths::home_dir);
        let projects = st
            .data
            .projects
            .clone()
            .or_else(|| home.as_ref().map(|h| st.default_projects_dir(h)))
            .unwrap_or_default();
        let index = if st.data.no_index {
            None
        } else {
            st.data.index.clone().or_else(|| {
                home.as_ref()
                    .map(|h| default_index_path(h, &projects, st.harness))
            })
        };
        let items = home.as_ref().and_then(|h| {
            kit_core::plan::Engine::new(kit_core::paths::Env::with_harness(
                h.clone(),
                &st.project_dir,
                st.harness,
            ))
            .items(kit_core::Scope::Project)
            .ok()
        });
        Sources {
            projects,
            index,
            limit_file: home
                .as_ref()
                .map(|h| crate::store::dir_of_for(h, st.harness).join("start-context-runs.json")),
            items,
            include_sandbox: st.filters.show_sandbox,
            project: st.filters.project.clone(),
            now: timeutil::now_secs(),
        }
    }
}

/// The overview's real data for the state, read now.
pub fn load(st: &State) -> Data {
    load_from(&Sources::from_state(st))
}

/// Read the transcripts (and the index, when there is one) and build the screen's data. A folder
/// that does not exist, or has no transcript, gives the empty state, not an error.
pub fn load_from(src: &Sources) -> Data {
    let mut idx = match &src.index {
        Some(p) => Index::load(p),
        None => Index {
            version: kit_usage::index::INDEX_VERSION,
            ..Default::default()
        },
    };
    if idx.files.is_empty() {
        // the first read of the window already built an index: start from it
        if let Some(warm) = crate::startup::warm_index(&src.projects) {
            idx = warm;
        }
    }
    if src.projects.is_dir() {
        if let Ok(stats) = idx.refresh(&src.projects) {
            if let Some(p) = &src.index {
                // rewrite the index only when this read changed it
                if stats.files_changed > 0 || stats.files_deleted > 0 || !p.exists() {
                    let _ = idx.save(p);
                }
            }
        }
    }
    week_from_index(&idx, src)
}

/// The YYYY-MM-DD date k days after day; None when day is not shaped like YYYY-MM-DD.
fn add_days(day: &str, k: i64) -> Option<String> {
    let t = timeutil::parse_iso(&format!("{day}T12:00:00Z"))?;
    Some(timeutil::day(t + k * 86400))
}

/// True when `s` has the shape `YYYY-MM-DD`; the day itself is not checked.
fn is_date(s: &str) -> bool {
    s.len() == 10 && s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-'
}

/// `T2` for Monday .. `T7` for Saturday, `CN` for Sunday.
fn weekday_label(day: &str) -> String {
    let t = timeutil::parse_iso(&format!("{day}T12:00:00Z")).unwrap_or(0);
    match (t.div_euclid(86400) + 3).rem_euclid(7) {
        6 => "CN".to_string(),
        n => format!("T{}", n + 2),
    }
}

/// The day and month numbers of a `YYYY-MM-DD` date; 0 when they are missing.
fn md(day: &str) -> (u32, u32) {
    let n = |r: std::ops::Range<usize>| day.get(r).and_then(|s| s.parse().ok()).unwrap_or(0);
    (n(8..10), n(5..7))
}

/// The icon of an agent kind, from the words in its name; `agent-main` by default.
fn agent_icon(kind: &str) -> &'static str {
    let k = kind.to_lowercase();
    if k.contains("tester-writer") {
        "agent-tester-writer"
    } else if k.contains("tester-execute") {
        "agent-tester-execute"
    } else if k.contains("test-runner") {
        "agent-test-runner"
    } else if k.contains("explor") {
        "agent-explorer"
    } else if k.contains("advisor") {
        "agent-advisor"
    } else {
        "agent-main"
    }
}

/// The overview's data from an index.
pub fn week_from_index(idx: &Index, src: &Sources) -> Data {
    let now = timeutil::iso(src.now);
    // the filter items always list every project; the numbers follow the project chosen
    let items = crate::screens::usage::project_list(idx, &now, src.include_sandbox);
    let narrowed;
    let idx = match &src.project {
        Some(p) => {
            narrowed = crate::screens::usage::narrow_to_project(idx, p);
            &narrowed
        }
        None => idx,
    };
    Data {
        items,
        ..week_of_index(idx, src, &now)
    }
}

/// The week of the (already narrowed) index; `items` is left empty for `week_from_index` to fill.
fn week_of_index(idx: &Index, src: &Sources, now: &str) -> Data {
    let now = now.to_string();
    let rows: Vec<_> = report::sessions(idx, &now, 120)
        .into_iter()
        .filter(|r| src.include_sandbox || !r.sandbox)
        // a transcript with no readable usage is not a session of the week (the CLI says
        // "no transcripts found" for it)
        .filter(|r| r.tokens.total() > 0 || r.running)
        .collect();
    if rows.is_empty() {
        return Data {
            empty: true,
            ..Default::default()
        };
    }
    let totals = report::totals_at(idx, src.include_sandbox, &now, 120);
    let costs = report::cost_totals(idx, &now, 120, src.include_sandbox);
    let excluded = report::running_excluded(idx, src.include_sandbox, &now, 120);

    let active: BTreeSet<&str> = totals
        .by_day
        .iter()
        .filter(|(d, t)| is_date(d) && t.total() > 0)
        .map(|(d, _)| d.as_str())
        .collect();
    // the week ends today (the machine's local day, as the report cuts days); a machine that has
    // had no usage for a week shows its latest week with usage instead, and says so
    let today = kit_usage::transcript::local_day(&now).unwrap_or_else(|| timeutil::day(src.now));
    let week_of = |end: &str| -> Vec<String> {
        (0..7)
            .rev()
            .filter_map(|i| add_days(end, -i))
            .collect::<Vec<_>>()
    };
    let this_week = week_of(&today);
    // a session that runs right now means the user is working today, whatever is final so far
    let current =
        active.is_empty() || excluded > 0 || this_week.iter().any(|d| active.contains(d.as_str()));
    let last = if current {
        today.clone()
    } else {
        active
            .iter()
            .next_back()
            .map(|d| d.to_string())
            .unwrap_or_else(|| today.clone())
    };
    let first = add_days(&last, -6).unwrap_or_else(|| last.clone());
    let window: Vec<String> = (0..7).filter_map(|i| add_days(&first, i)).collect();

    let mut days = Vec::new();
    let (mut total, mut input, mut cache_read, mut cache_write) = (0u64, 0u64, 0u64, 0u64);
    let mut usd = 0.0;
    let mut priced = false;
    let mut estimated = false;
    for d in &window {
        let tokens = totals.by_day.get(d).map_or(0, |t| t.total());
        if let Some(t) = totals.by_day.get(d) {
            input += t.input;
            cache_read += t.cache_read;
            cache_write += t.cache_write();
        }
        total += tokens;
        if let Some(c) = costs.by_day.get(d) {
            if let Some(u) = c.cost_usd {
                usd += u;
                priced = true;
            }
            if c.cost_source != "cost-state" || c.unpriced > 0 {
                estimated = true;
            }
        }
        days.push(Day {
            label: weekday_label(d),
            tokens,
        });
    }
    let cost = if priced {
        Cost::Usd { usd, estimated }
    } else if total == 0 {
        Cost::Pending
    } else {
        Cost::Unpriced
    };

    // the streak: consecutive days with usage, back from today (or from yesterday while today has
    // none yet); unknown when the week shown is an old one
    let streak = if !current {
        None
    } else {
        let yesterday = add_days(&today, -1).unwrap_or_default();
        // a session that runs now makes today an active day
        let start = if active.contains(today.as_str()) || excluded > 0 {
            Some(today.clone())
        } else if active.contains(yesterday.as_str()) {
            Some(yesterday)
        } else {
            None
        };
        start.map(|mut d| {
            let mut n = 0u32;
            while active.contains(d.as_str()) || (excluded > 0 && d == today) {
                n += 1;
                match add_days(&d, -1) {
                    Some(p) => d = p,
                    None => break,
                }
            }
            n
        })
    };

    let denom = input + cache_read + cache_write;
    let cache_hit = (denom > 0).then_some(cache_read as f64 / denom as f64);

    // sessions and projects of the week
    let in_window = |ts: &Option<String>| {
        ts.as_deref()
            .and_then(kit_usage::transcript::local_day)
            .is_some_and(|d| window.contains(&d))
    };
    let week_rows: Vec<_> = rows
        .iter()
        .filter(|r| in_window(&r.last_ts) || in_window(&r.first_ts))
        .collect();
    let projects: BTreeSet<String> = week_rows
        .iter()
        .map(|r| match r.cwd.as_deref() {
            Some(c) if !c.is_empty() => match c.find("/.claude/worktrees/") {
                Some(i) if i > 0 => c[..i].to_string(),
                _ => c.to_string(),
            },
            _ => r.project_dir.clone(),
        })
        .collect();

    // the agents of the newest session
    let newest = &rows[0];
    let mut agents = vec![Agent {
        icon: "agent-main".into(),
        name: "main".into(),
        status: if newest.running {
            Status::Running
        } else if newest.ended_cleanly == Some(false) {
            Status::Failed
        } else {
            Status::Done
        },
    }];
    let mut subs: Vec<_> = idx
        .files
        .values()
        .filter(|e| e.agg.is_subagent && e.parent_session.as_deref() == Some(&newest.session_id))
        .collect();
    subs.sort_by(|a, b| a.agg.first_ts.cmp(&b.agg.first_ts));
    for e in subs {
        let kind = e.agent_type.clone().unwrap_or_else(|| "agent".into());
        let status = if e.agg.pending_issue {
            Status::Failed
        } else if newest.running && e.finished != Some(true) {
            Status::Running
        } else {
            Status::Done
        };
        agents.push(Agent {
            icon: agent_icon(&kind).into(),
            name: kind,
            status,
        });
    }
    agents.truncate(5);

    let limit = src
        .limit_file
        .as_deref()
        .map_or(runs::DEFAULT_LIMIT, |p| runs::RunStore::load(p).limit);
    let context = rows
        .iter()
        .find_map(|r| r.start_tokens)
        .map(|tokens| Context { tokens, limit });
    let unused = src.items.as_ref().map(|items| {
        let unused: Vec<_> = kit_usage::loaded::loaded_vs_used(items, idx)
            .into_iter()
            .filter(|r| r.used == 0)
            .collect();
        Unused {
            count: unused.len(),
            tokens: unused.iter().map(|r| r.est_tokens).sum(),
        }
    });

    Data {
        empty: false,
        latest_week: !current,
        first_day: md(&first),
        last_day: md(&last),
        projects: projects.len(),
        sessions: week_rows.len(),
        total_tokens: total,
        cost: Some(cost),
        running_note: excluded > 0,
        days,
        streak,
        cache_hit,
        session: Some(newest.session_id.chars().take(6).collect()),
        agents,
        context,
        unused,
        items: Vec::new(),
    }
}
