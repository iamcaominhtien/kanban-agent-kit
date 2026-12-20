//! The Jobs and Inbox tabs, the setup rows of the Bundles tab, the run history, and what they
//! stage. Everything follows the rest of the TUI: choose, stage (a `*` appears), `w` previews the
//! diff, `y` writes, Esc cancels. Nothing is written before `y`.
use super::*;
use kit_core::inbox::{self, Item};
use kit_core::jobs::{JobSpec, Trigger, Work};
use kit_core::{jobrun, jobs, learner, setup};
use serde_json::Value;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// What the user stages on an inbox proposal: apply, reject, mark done, or forget it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InboxAct {
    /// Write the proposal into its file as a lesson.
    Apply,
    /// Reject it: the next learner run is told not to propose it again.
    Reject,
    /// Mark it done: the user put it in place by hand.
    Done,
    /// Take an applied lesson out of its file again.
    Forget,
}

/// What the user stages on an installed setup row in the Bundles tab.
#[derive(Clone, Debug)]
pub enum SetupAct {
    /// Remove the installed setup.
    Remove,
    /// Install the setup file again over the installed one (a newer version).
    Update(Box<Op>, String),
}

/// How the TUI starts a background run: a function so a test can watch instead of spawning.
pub type Spawner = Box<dyn Fn(&[String])>;

/// State of the Jobs, Inbox and setup rows: what was read from disk and what is staged.
pub struct AutoState {
    /// The job definitions, as read from disk.
    jobs: Vec<JobSpec>,
    /// The run history, oldest first, kept to the last 400 runs.
    runs: Vec<jobrun::RunRecord>,
    /// The inbox proposals, as read from disk.
    items: Vec<Item>,
    /// The installed setup records, as JSON.
    setups: Vec<Value>,
    /// Whether the lists above were read since the last write.
    loaded: bool,
    /// A write invalidated what was read: the next tick rereads it, even with a popup open.
    stale: bool,
    /// Job files that could not be read (name and why).
    bad_jobs: Vec<String>,
    /// When the files were last checked, so the poll runs about once a second.
    last_poll: Instant,
    /// Staged on/off switches (true = on).
    job_switch: BTreeMap<String, bool>,
    /// Jobs to start in the background after `y`.
    job_run: BTreeSet<String>,
    /// Staged budget changes: (per run, per day) in US dollars.
    job_budget: BTreeMap<String, (Option<f64>, Option<f64>)>,
    /// The staged inbox actions, by proposal id.
    inbox_acts: BTreeMap<u64, InboxAct>,
    /// When each approval was staged: the time its record gets, so the preview and the write
    /// show the same text.
    inbox_at: BTreeMap<u64, String>,
    /// The staged setup actions, by setup id.
    setup_acts: BTreeMap<String, SetupAct>,
    /// Set by `e`: the proposal to edit in `$EDITOR`; the main loop takes it.
    pub editor: Option<(u64, String)>,
    /// Starts a background run from its arguments. A test replaces it to watch the calls.
    pub spawn: Spawner,
    /// How many lines the open history view is scrolled.
    pub history_scroll: u16,
    /// How many lines the open diff preview is scrolled.
    pub preview_scroll: u16,
}

/// What the Auto tabs show that can change by itself (see `shown_state`).
#[derive(PartialEq)]
struct Shown {
    /// The run id and status of the newest run, if there is one.
    last_run: Option<(String, String)>,
    /// How many run records were read.
    runs: usize,
    /// How many inbox proposals were read.
    items: usize,
    /// How many inbox proposals are pending.
    pending: usize,
    /// Each job's enabled flag, in job order.
    jobs_on: Vec<bool>,
    /// For each job, whether a run holds its lock now.
    jobs_running: Vec<bool>,
}

impl AutoState {
    /// An empty state: nothing is read yet and nothing is staged.
    pub fn new() -> AutoState {
        AutoState {
            jobs: Vec::new(),
            runs: Vec::new(),
            items: Vec::new(),
            setups: Vec::new(),
            loaded: false,
            stale: false,
            bad_jobs: Vec::new(),
            last_poll: Instant::now(),
            job_switch: BTreeMap::new(),
            job_run: BTreeSet::new(),
            job_budget: BTreeMap::new(),
            inbox_acts: BTreeMap::new(),
            inbox_at: BTreeMap::new(),
            setup_acts: BTreeMap::new(),
            editor: None,
            preview_scroll: 0,
            history_scroll: 0,
            spawn: Box::new(|args: &[String]| {
                let a: Vec<&str> = args.iter().map(String::as_str).collect();
                crate::auto::spawn_detached(&a);
            }),
        }
    }

    /// How many changes are staged on the Jobs, Inbox and Bundles rows.
    pub fn staged_count(&self) -> usize {
        self.job_switch.len()
            + self.job_run.len()
            + self.job_budget.len()
            + self.inbox_acts.len()
            + self.setup_acts.len()
    }

    /// Reads the jobs, the run history, the inbox and the setup records from disk.
    fn reload(&mut self, env: &kit_core::Env) {
        let (list, bad) = jobs::load_all(env);
        self.jobs = list;
        self.bad_jobs = bad;
        let mut runs = jobrun::read_runs(env);
        if runs.len() > 400 {
            runs = runs.split_off(runs.len() - 400);
        }
        self.runs = runs;
        self.items = inbox::list(env).unwrap_or_default();
        self.setups = setup::read_records(env).unwrap_or_default();
        self.loaded = true;
    }

    /// Reads everything, unless it was read since the last write.
    fn ensure(&mut self, env: &kit_core::Env) {
        if !self.loaded {
            self.reload(env);
        }
    }

    /// Forget what was read: the next draw reads again (after a write).
    pub fn invalidate(&mut self) {
        self.stale = self.stale || self.loaded;
        self.loaded = false;
    }

    /// The job's newest run among the last 400 records read; None if it has none there.
    fn last_run(&self, job: &str) -> Option<&jobrun::RunRecord> {
        self.runs.iter().rev().find(|r| r.job == job)
    }

    /// The inbox proposals shown: pending ones first, then applied ones, each by id.
    fn visible_items(&self) -> Vec<&Item> {
        let mut v: Vec<&Item> = self
            .items
            .iter()
            .filter(|i| i.status == "pending" || i.status == "applied")
            .collect();
        v.sort_by_key(|a| (a.status != "pending", a.id));
        v
    }

    /// How many installed setups the Bundles tab lists below its bundles.
    pub fn setup_count(&self) -> usize {
        self.setups.len()
    }

    /// The setup record at row `i`, or null when there is none.
    pub fn setup_rec(&self, i: usize) -> Value {
        self.setups.get(i).cloned().unwrap_or(Value::Null)
    }

    /// The id of the setup at row `i`, if there is one.
    pub fn setup_id(&self, i: usize) -> Option<String> {
        self.setups
            .get(i)
            .and_then(|r| r["id"].as_str())
            .map(str::to_string)
    }

    /// The action staged on the setup `id`, if any.
    pub fn setup_staged(&self, id: &str) -> Option<&SetupAct> {
        self.setup_acts.get(id)
    }

    /// Whether tab has setup, job or inbox actions staged (tabs 7, 8, 9); bundle ops are not counted.
    pub fn tab_has_staged(&self, tab: usize) -> bool {
        match tab {
            7 => !self.setup_acts.is_empty(),
            8 => {
                !self.job_switch.is_empty()
                    || !self.job_run.is_empty()
                    || !self.job_budget.is_empty()
            }
            9 => !self.inbox_acts.is_empty(),
            _ => false,
        }
    }

    /// Forgets everything staged and reads the files again next time.
    pub fn clear_staged(&mut self) {
        self.job_switch.clear();
        self.job_run.clear();
        self.job_budget.clear();
        self.inbox_acts.clear();
        self.inbox_at.clear();
        self.setup_acts.clear();
        self.invalidate();
    }

    /// The engine operations of what is staged.
    pub fn ops(&self) -> Vec<Op> {
        let mut ops = Vec::new();
        for (id, on) in &self.job_switch {
            ops.push(Op::JobEnable(id.clone(), *on));
        }
        for (id, (run, day)) in &self.job_budget {
            ops.push(Op::JobBudget(id.clone(), *run, *day));
        }
        for (id, a) in &self.setup_acts {
            match a {
                SetupAct::Remove => {
                    ops.push(Op::SetupRemove(setup::SetupRemove { id: id.clone() }))
                }
                SetupAct::Update(op, _) => ops.push((**op).clone()),
            }
        }
        for (id, a) in &self.inbox_acts {
            let Some(it) = self.items.iter().find(|i| i.id == *id) else {
                continue;
            };
            match a {
                InboxAct::Apply => ops.push(Op::LessonApply(kit_core::lesson::LessonApply {
                    item: it.clone(),
                    at: self.inbox_at.get(id).cloned(),
                })),
                InboxAct::Forget => ops.push(Op::LessonRemove(kit_core::lesson::LessonRemove {
                    item: *id,
                })),
                InboxAct::Reject | InboxAct::Done => {}
            }
        }
        ops
    }

    /// Lines for the preview about what is not a file change (a background run, a rejection).
    pub fn extra_text(&mut self, env: &kit_core::Env) -> String {
        let mut s = String::new();
        for id in &self.job_run {
            let line = match jobs::load(env, id) {
                Ok(spec) => match &spec.work {
                    Work::Learner(l) => match learner::preview(env, &spec, l, kit_core::timeutil::now_secs()) {
                        Ok(e) => format!(
                            "start in the background now: kanban-kit jobs run {id} --yes\n  reads {} finished session(s) in {} call(s), rough price ${:.4}; caps ${:.4} per run, ${:.4} per day",
                            e.sessions, e.calls, e.cost_usd, spec.budget.per_run_usd, spec.budget.per_day_usd
                        ),
                        Err(e) => format!("start in the background now: {id} ({e})"),
                    },
                    Work::Docs(d) => format!(
                        "start in the background now: kanban-kit jobs run {id} --yes\n  runs the approved command: {}",
                        d.command
                    ),
                },
                Err(e) => format!("cannot start {id}: {e}"),
            };
            s.push_str(&line);
            s.push('\n');
        }
        for (id, a) in &self.inbox_acts {
            let text = self
                .items
                .iter()
                .find(|i| i.id == *id)
                .map(|i| i.text.lines().next().unwrap_or("").to_string())
                .unwrap_or_default();
            match a {
                InboxAct::Reject => s.push_str(&format!("reject proposal #{id}: {text}\n  the next run is told not to propose it again\n")),
                InboxAct::Done => s.push_str(&format!("mark proposal #{id} done (you put it in place yourself): {text}\n")),
                InboxAct::Apply | InboxAct::Forget => {}
            }
        }
        if !s.is_empty() {
            s = format!("\nNot file changes (done after y):\n{s}");
        }
        s
    }

    /// Whether something staged is not a file change: a background run, a rejection or a done mark.
    pub fn has_extras(&self) -> bool {
        !self.job_run.is_empty()
            || self
                .inbox_acts
                .values()
                .any(|a| matches!(a, InboxAct::Reject | InboxAct::Done))
    }

    /// After the engine wrote: update the inbox, start the background runs. Returns a line.
    pub fn after_commit(&mut self, env: &kit_core::Env) -> String {
        let now = kit_core::timeutil::iso(kit_core::timeutil::now_secs());
        for (id, a) in self.inbox_acts.clone() {
            let _ = match a {
                InboxAct::Apply => inbox::update(env, id, |i| {
                    i.status = "applied".into();
                    i.decided = Some(now.clone());
                    i.applied_block = if i.kind == "add" {
                        Some(kit_core::lesson::block_id(i.id))
                    } else {
                        i.block.clone()
                    };
                    Ok(())
                })
                .map(|_| ()),
                InboxAct::Reject => inbox::reject(env, id, "").map(|_| ()),
                InboxAct::Done => inbox::update(env, id, |i| {
                    i.status = "done".into();
                    i.decided = Some(now.clone());
                    i.note = "done by hand".into();
                    Ok(())
                })
                .map(|_| ()),
                InboxAct::Forget => inbox::update(env, id, |i| {
                    i.status = "removed".into();
                    i.note = "taken out of its file by you".into();
                    Ok(())
                })
                .map(|_| ()),
            };
        }
        let mut started = Vec::new();
        for id in &self.job_run {
            (self.spawn)(&[
                "jobs".to_string(),
                "run".to_string(),
                id.clone(),
                "--yes".to_string(),
            ]);
            started.push(id.clone());
        }
        self.clear_staged();
        if started.is_empty() {
            String::new()
        } else {
            format!(
                " Started in the background: {} (the Jobs tab shows its progress).",
                started.join(", ")
            )
        }
    }

    /// A write failed because a proposal went out of date: remember that in the inbox.
    pub fn on_commit_error(&mut self, env: &kit_core::Env, msg: &str) {
        // the CLI applied it meanwhile: the staged approval is stale, drop it
        for id in self.inbox_acts.keys().copied().collect::<Vec<_>>() {
            if msg.contains(&format!("proposal {id} is already applied")) {
                self.inbox_acts.remove(&id);
                self.inbox_at.remove(&id);
                self.invalidate();
            }
        }
        if !msg.contains("is outdated") {
            return;
        }
        for (id, a) in self.inbox_acts.clone() {
            let pending = inbox::get(env, id)
                .map(|i| i.status == "pending")
                .unwrap_or(false);
            if a == InboxAct::Apply
                && pending
                && msg.contains(&format!("proposal {id} is outdated"))
            {
                let m = msg.to_string();
                let _ = inbox::update(env, id, |i| {
                    i.status = "outdated".into();
                    i.note = m;
                    Ok(())
                });
            }
        }
        self.invalidate();
    }

    /// Everything the tab shows that can change by itself, to compare before and after a reload.
    fn shown_state(&self, env: &kit_core::Env) -> Shown {
        Shown {
            last_run: self
                .runs
                .last()
                .map(|r| (r.run_id.clone(), r.status.clone())),
            runs: self.runs.len(),
            items: self.items.len(),
            pending: self.items.iter().filter(|i| i.status == "pending").count(),
            jobs_on: self.jobs.iter().map(|j| j.enabled).collect(),
            jobs_running: self
                .jobs
                .iter()
                .map(|j| kit_core::jobexec::running(env, &j.id).is_some())
                .collect(),
        }
    }

    /// Reread the job files, the history and the inbox about once a second. True when what is
    /// shown changed.
    pub fn tick(&mut self, env: &kit_core::Env) -> bool {
        if self.last_poll.elapsed() < Duration::from_millis(900) {
            return false;
        }
        self.last_poll = Instant::now();
        if !self.loaded {
            if self.stale {
                self.stale = false;
                self.reload(env);
                return true;
            }
            return false;
        }
        let before = self.shown_state(env);
        self.reload(env);
        let after = self.shown_state(env);
        before != after
    }

    /// Saves the edited text of proposal `id` to the inbox, then reads the files again.
    pub fn finish_edit(&mut self, env: &kit_core::Env, id: u64, text: &str) -> Result<(), String> {
        inbox::set_text(env, id, text)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        self.invalidate();
        Ok(())
    }
}

impl Default for AutoState {
    fn default() -> Self {
        AutoState::new()
    }
}

/// A short label for a job's trigger, as the Jobs tab shows it.
fn trigger_short(t: &Trigger) -> String {
    match t {
        Trigger::Manual => "by hand".into(),
        Trigger::Git { event, .. } => format!("git {event}"),
        Trigger::SessionStart => "session start".into(),
    }
}

/// How long ago an ISO time was, as a short phrase such as 5 min ago.
fn ago(iso: &str) -> String {
    let Some(t) = kit_core::timeutil::parse_iso(iso) else {
        return iso.to_string();
    };
    let d = (kit_core::timeutil::now_secs() - t).max(0);
    match d {
        0..=89 => "just now".into(),
        90..=5399 => format!("{} min ago", d / 60),
        5400..=129_599 => format!("{} h ago", d / 3600),
        _ => format!("{} days ago", d / 86400),
    }
}

impl App {
    /// The environment the Auto tabs read and write with.
    fn auto_env(&self) -> kit_core::Env {
        self.engine.env.clone()
    }

    /// The id of the proposal under the Inbox cursor.
    fn inbox_cursor_id(&self) -> Option<u64> {
        self.auto.visible_items().get(self.sel[9]).map(|i| i.id)
    }

    /// The Inbox list reorders when a proposal changes state: the cursor follows its proposal.
    fn inbox_cursor_to(&mut self, id: Option<u64>) {
        if let Some(id) = id {
            if let Some(pos) = self.auto.visible_items().iter().position(|i| i.id == id) {
                self.sel[9] = pos;
            }
        }
    }

    /// Reads the Auto tabs' data if not loaded yet or a write made it stale; the Inbox cursor stays.
    pub(super) fn auto_load(&mut self) {
        let env = self.auto_env();
        if self.auto.loaded {
            return;
        }
        let keep = self.inbox_cursor_id();
        self.auto.ensure(&env);
        self.inbox_cursor_to(keep);
    }

    /// Polls the files about once a second. True when what is shown changed.
    pub fn auto_tick(&mut self) -> bool {
        let env = self.auto_env();
        let keep = self.inbox_cursor_id();
        let changed = self.auto.tick(&env);
        if changed {
            self.inbox_cursor_to(keep);
        }
        changed
    }

    /// How many jobs the Jobs tab lists.
    pub(super) fn jobs_rows(&mut self) -> usize {
        self.auto_load();
        self.auto.jobs.len()
    }

    /// How many proposals the Inbox tab lists.
    pub(super) fn inbox_rows(&mut self) -> usize {
        self.auto_load();
        self.auto.visible_items().len()
    }

    /// How many setup rows the Bundles tab adds below its bundle rows.
    pub(super) fn bundle_rows_extra(&mut self) -> usize {
        self.auto_load();
        self.auto.setup_count()
    }

    /// After a write: applies the staged inbox actions and starts the staged runs. Returns a note.
    pub(super) fn after_commit_auto(&mut self) -> String {
        let env = self.auto_env();
        self.auto.after_commit(&env)
    }

    /// Tells the auto state that a write failed, so stale staged proposals are dropped.
    pub(super) fn commit_error_auto(&mut self, msg: &str) {
        let env = self.auto_env();
        self.auto.on_commit_error(&env, msg);
    }

    /// The preview lines for staged items that are not file changes.
    pub(super) fn extra_text_auto(&mut self) -> String {
        let env = self.auto_env();
        self.auto.extra_text(&env)
    }

    /// The finished edit of a proposal (the main loop calls this after the editor closed).
    pub fn apply_edit(&mut self, id: u64, text: &str) {
        let env = self.auto_env();
        match self.auto.finish_edit(&env, id, text) {
            Ok(()) => {
                self.mode = Mode::Message(format!(
                    "proposal #{id} updated: {} lines",
                    text.lines().count()
                ))
            }
            Err(e) => self.mode = Mode::Message(format!("not changed: {e}")),
        }
    }

    /// Keys of the Jobs and Inbox tabs. True when the key was used here.
    pub(super) fn auto_key(&mut self, k: KeyEvent) -> bool {
        self.auto_load();
        match (self.tab, k.code) {
            (8, KeyCode::Char(' ')) => {
                self.job_switch_toggle();
                true
            }
            (8, KeyCode::Char('r')) => {
                self.job_run_toggle();
                true
            }
            (8, KeyCode::Char('b')) => {
                if self.auto.jobs.get(self.sel[8]).is_some() {
                    self.mode = Mode::JobBudget(String::new());
                }
                true
            }
            (8, KeyCode::Enter) => {
                let i = self.sel[8];
                if let Some(j) = self.auto.jobs.get(i) {
                    self.mode = Mode::JobHistory(j.id.clone());
                }
                true
            }
            (9, KeyCode::Char(' ') | KeyCode::Char('a')) => {
                self.inbox_stage(InboxAct::Apply);
                true
            }
            (9, KeyCode::Char('x')) => {
                self.inbox_stage(InboxAct::Reject);
                true
            }
            (9, KeyCode::Char('D')) => {
                self.inbox_stage(InboxAct::Done);
                true
            }
            (9, KeyCode::Char('f')) => {
                self.inbox_stage(InboxAct::Forget);
                true
            }
            (9, KeyCode::Char('e')) => {
                let it = self
                    .auto
                    .visible_items()
                    .get(self.sel[9])
                    .map(|i| (*i).clone());
                match it {
                    Some(i) if i.status == "pending" => {
                        self.auto.editor = Some((i.id, i.text.clone()))
                    }
                    Some(i) => {
                        self.mode = Mode::Message(format!(
                            "proposal #{} is {}: only a pending one can be edited",
                            i.id, i.status
                        ))
                    }
                    None => {}
                }
                true
            }
            _ => false,
        }
    }

    /// Space on a job row: stages turning the job on or off, or unstages it.
    fn job_switch_toggle(&mut self) {
        let Some(j) = self.auto.jobs.get(self.sel[8]).cloned() else {
            return;
        };
        if self.auto.job_switch.remove(&j.id).is_some() {
            return;
        }
        self.auto.job_switch.insert(j.id.clone(), !j.enabled);
    }

    /// r on a job row: stages a background run, or unstages it; refused while the job runs.
    fn job_run_toggle(&mut self) {
        let Some(j) = self.auto.jobs.get(self.sel[8]).cloned() else {
            return;
        };
        if self.auto.job_run.remove(&j.id) {
            return;
        }
        if let Some((pid, since)) = kit_core::jobexec::running(&self.auto_env(), &j.id) {
            self.mode = Mode::Message(format!(
                "{} is running now (process {pid}, since {since}). A second run cannot start while the first holds the lock: wait for it to finish (this tab updates by itself), then press r again.",
                j.id
            ));
            return;
        }
        self.auto.job_run.insert(j.id);
    }

    /// Enter in the budget prompt: "PER_RUN PER_DAY" in US dollars; `-` leaves one as it is.
    pub(super) fn stage_job_budget(&mut self, text: &str) {
        let Some(j) = self.auto.jobs.get(self.sel[8]).cloned() else {
            self.mode = Mode::List;
            return;
        };
        let words: Vec<&str> = text.split_whitespace().collect();
        let parse = |w: &str| -> Result<Option<f64>, String> {
            if w == "-" {
                return Ok(None);
            }
            match w.trim_start_matches('$').parse::<f64>() {
                Ok(v) if v.is_finite() && v > 0.0 => Ok(Some(v)),
                _ => Err(format!("{w:?} is not an amount above zero")),
            }
        };
        let res = match words.as_slice() {
            [a] => parse(a).map(|a| (a, None)),
            [a, b] => parse(a).and_then(|a| parse(b).map(|b| (a, b))),
            _ => Err("type the most per run, then the most per day, in US dollars (for example 0.05 0.25); - keeps one as it is".into()),
        };
        match res {
            Ok((None, None)) => {
                self.auto.job_budget.remove(&j.id);
                self.mode = Mode::List;
            }
            Ok((run, day)) => {
                self.auto.job_budget.insert(j.id, (run, day));
                self.mode = Mode::List;
            }
            Err(e) => self.mode = Mode::Message(format!("not staged: {e}")),
        }
    }

    /// Stages the action on the proposal under the cursor, or unstages it if already staged.
    fn inbox_stage(&mut self, act: InboxAct) {
        let Some(it) = self
            .auto
            .visible_items()
            .get(self.sel[9])
            .map(|i| (*i).clone())
        else {
            return;
        };
        if self.auto.inbox_acts.get(&it.id) == Some(&act) {
            self.auto.inbox_acts.remove(&it.id);
            return;
        }
        let ok = match act {
            InboxAct::Apply | InboxAct::Reject | InboxAct::Done => it.status == "pending",
            InboxAct::Forget => it.status == "applied",
        };
        if !ok {
            self.mode = Mode::Message(format!(
                "proposal #{} is {}: that key does not apply to it",
                it.id, it.status
            ));
            return;
        }
        // a suggestion cannot be written by the kit: say so now, not after y
        if act == InboxAct::Apply {
            if let Ok(c) = kit_core::router::Category::parse(&it.category) {
                if let Ok(r) = kit_core::router::route(&self.engine.env, c) {
                    if let kit_core::router::Destination::Suggestion { place } = r.destination {
                        self.mode = Mode::Message(format!(
                            "proposal #{} is a suggestion for {place}: the kit does not write it. Put the text there yourself, then press D to mark it done",
                            it.id
                        ));
                        return;
                    }
                }
            }
        }
        self.auto.inbox_acts.insert(it.id, act);
        self.auto.inbox_at.insert(
            it.id,
            kit_core::timeutil::iso(kit_core::timeutil::now_secs()),
        );
    }

    /// `U` on a setup row, or Enter in the setup-file prompt.
    pub(super) fn stage_setup_update(&mut self, path_text: &str) {
        let path = std::path::PathBuf::from(path_text.trim());
        let text = match setup::read_setup_text_for(path_text, self.engine.env.harness) {
            Ok(t) => t,
            Err(e) => {
                self.mode = Mode::Message(format!("not staged: {e}"));
                return;
            }
        };
        let def = match setup::SetupDef::parse(&text) {
            Ok(d) => d,
            Err(e) => {
                self.mode = Mode::Message(format!("not staged: {e}"));
                return;
            }
        };
        let needs_binary = def
            .artifacts
            .iter()
            .any(|a| matches!(a, setup::Artifact::GitHook { .. }));
        let binary = if needs_binary {
            match crate::cli::resolve_hook_binary(&None) {
                Ok(b) => b,
                Err(e) => {
                    self.mode = Mode::Message(format!("not staged: {e}"));
                    return;
                }
            }
        } else {
            std::path::PathBuf::new()
        };
        let id = def.id.clone();
        let op = Op::SetupInstall(setup::SetupInstall {
            def,
            binary,
            allow_tracked_hook: false,
            replace: true,
        });
        let installed = self.auto.setups.iter().any(|r| r["id"] == id.as_str());
        self.auto.setup_acts.insert(
            id.clone(),
            SetupAct::Update(Box::new(op), path.display().to_string()),
        );
        self.mode = if installed {
            Mode::List
        } else {
            Mode::Message(format!(
                "staged: install of setup {id} from {} (w shows what it writes, y writes it)",
                path.display()
            ))
        };
    }

    /// Space on a setup row: stage (or unstage) its removal.
    pub(super) fn setup_remove_toggle(&mut self, i: usize) {
        let Some(id) = self.auto.setup_id(i) else {
            return;
        };
        if self.auto.setup_acts.remove(&id).is_none() {
            self.auto.setup_acts.insert(id, SetupAct::Remove);
        }
    }

    /// `U` on a setup row opens the prompt for the setup file.
    pub(super) fn setup_update_prompt(&mut self, i: usize) {
        if self.auto.setup_id(i).is_some() {
            self.mode = Mode::SetupFile(String::new());
        }
    }

    // ---- drawing ----

    /// Draws the Jobs tab: each job with its state, last run and cost, and today's spend.
    pub(super) fn draw_jobs(&mut self, f: &mut Frame, area: Rect) {
        self.auto_load();
        let n = self.auto.jobs.len();
        let sel = self.sel[8].min(n.saturating_sub(1));
        let env = self.auto_env();
        let today = kit_core::timeutil::day(kit_core::timeutil::now_secs());
        let spent = self
            .auto
            .runs
            .iter()
            .filter(|r| r.started.starts_with(&today))
            .map(|r| r.cost_usd)
            .sum::<f64>()
            + 0.0;
        let estimated = self
            .auto
            .runs
            .iter()
            .any(|r| r.started.starts_with(&today) && r.cost_estimated);
        let bad = self.auto.bad_jobs.len();
        let title = Line::from(vec![
            Span::styled(" Jobs ", st_bold()),
            Span::styled(
                if bad > 0 {
                    format!(" {bad} job file(s) cannot be read: `kanban-kit jobs list` names them ")
                } else {
                    String::new()
                },
                st_err(),
            ),
            Span::styled(
                format!(
                    " row {}/{n}  spent today ${spent:.4}{} ",
                    if n == 0 { 0 } else { sel + 1 },
                    if estimated {
                        " (includes estimates)"
                    } else {
                        ""
                    }
                ),
                st_dim(),
            ),
        ]);
        let block = panel(title);
        let inner = block.inner(area);
        f.render_widget(block, area);
        if n == 0 {
            f.render_widget(
                Paragraph::new(vec![
                    Line::from(""),
                    Line::styled("  No jobs yet.", st_dim()),
                    Line::styled("  A setup installs them: `kanban-kit setups install FILE`, or ask the kk-setup skill.", st_dim()),
                ]),
                inner,
            );
            return;
        }
        // what is left of the row after the fixed columns
        let last_w = (inner.width as usize).saturating_sub(4 + 15 + 12 + 16 + 4);
        let rows: Vec<Row> = self
            .auto
            .jobs
            .iter()
            .enumerate()
            .map(|(i, j)| {
                let is_sel = i == sel;
                let st = |x: Style| if is_sel { Style::default() } else { x };
                let staged_sw = self.auto.job_switch.get(&j.id).copied();
                let staged_bu = self.auto.job_budget.contains_key(&j.id);
                let running = self.auto.job_run.contains(&j.id);
                let on = staged_sw.unwrap_or(j.enabled);
                let mark = match (staged_sw, on) {
                    (Some(_), true) => "[+]",
                    (Some(_), false) => "[-]",
                    (None, true) => "[x]",
                    (None, false) => "[ ]",
                };
                let mark_style = if staged_sw.is_some() {
                    st_pend()
                } else if on {
                    st_on()
                } else {
                    st_dim()
                };
                let live = kit_core::jobexec::running(&env, &j.id).is_some();
                let last = self
                    .auto
                    .last_run(&j.id)
                    .map(|r| {
                        let s = if live || r.status == "running" {
                            "running now".to_string()
                        } else if r.status == "running" {
                            "running".to_string()
                        } else {
                            let full =
                                format!("{} {} ${:.4}", r.status, ago(&r.started), r.cost_usd);
                            if full.chars().count() <= last_w {
                                full
                            } else {
                                // too narrow: the cost matters more than how long ago
                                format!("{} ${:.4}", r.status, r.cost_usd)
                            }
                        };
                        (s, r.status.clone())
                    })
                    .unwrap_or((
                        if live { "running now" } else { "never run" }.into(),
                        String::new(),
                    ));
                let last_style = match last.1.as_str() {
                    "ok" => st_on(),
                    "failed" => st_err(),
                    "stopped" | "skipped" => st_warn(),
                    _ => st_dim(),
                };
                let next = if live {
                    "running now".to_string()
                } else {
                    kit_core::jobexec::next_run_text(&env, j)
                };
                let name = if staged_sw.is_some() || running || staged_bu {
                    format!("{} *{}", j.id, if running { " run" } else { "" })
                } else {
                    j.id.clone()
                };
                Row::new(vec![
                    Cell::from(format!(" {mark}")).style(st(mark_style)),
                    Cell::from(name).style(st(if staged_sw.is_some() || running || staged_bu {
                        st_pend()
                    } else {
                        Style::default()
                    })),
                    Cell::from(trigger_short(&j.trigger)),
                    Cell::from(next).style(st(if live { st_pend() } else { st_dim() })),
                    Cell::from(last.0).style(st(last_style)),
                ])
            })
            .collect();
        let table_h = ((n + 1) as u16).min((inner.height * 2 / 5).max(2));
        let table_area = Rect {
            height: table_h.min(inner.height),
            ..inner
        };
        let table = Table::new(
            rows,
            [
                Constraint::Length(4),
                Constraint::Length(15),
                Constraint::Length(12),
                Constraint::Length(16),
                Constraint::Min(8),
            ],
        )
        .column_spacing(1)
        .header(Row::new(["", "Job", "Starts", "Next", "Last run, cost"]).style(st_head()))
        .row_highlight_style(Style::default().add_modifier(Modifier::REVERSED));
        let mut ts = TableState::default();
        ts.select(Some(sel));
        f.render_stateful_widget(table, table_area, &mut ts);

        let j = self.auto.jobs[sel].clone();
        let sep_y = inner.y + table_h;
        if sep_y >= inner.bottom() {
            return;
        }
        let head = format!(" {} ", j.id);
        let Some(detail) = draw_rule_and_detail(f, area, inner, sep_y, head) else {
            return;
        };
        let w = detail.width as usize;
        let mut lines: Vec<Line> = Vec::new();
        if let Some(on) = self.auto.job_switch.get(&j.id) {
            lines.extend(wrap_labeled(
                "Staged: ",
                &format!(
                    "will be turned {}; w reviews first",
                    if *on { "on" } else { "off" }
                ),
                w,
                st_pend(),
                st_pend(),
            ));
        }
        if self.auto.job_run.contains(&j.id) {
            lines.extend(wrap_labeled(
                "Staged: ",
                "will start now in the background; w shows what it reads and what it may cost",
                w,
                st_pend(),
                st_pend(),
            ));
        }
        if let Some((run, day)) = self.auto.job_budget.get(&j.id) {
            let part = |name: &str, v: &Option<f64>| {
                v.map(|v| format!("{name} ${v:.4}"))
                    .unwrap_or_else(|| format!("{name} unchanged"))
            };
            lines.extend(wrap_labeled(
                "Staged: ",
                &format!(
                    "budget: {}, {}; w reviews first",
                    part("per run", run),
                    part("per day", day)
                ),
                w,
                st_pend(),
                st_pend(),
            ));
        }
        if !j.description.is_empty() {
            lines.extend(wrap(&j.description, w).into_iter().map(Line::from));
        }
        match &j.work {
            Work::Docs(d) => {
                lines.extend(wrap_labeled(
                    "kind     ",
                    "deterministic: no model is called",
                    w,
                    st_dim(),
                    Style::default(),
                ));
                lines.extend(wrap_labeled(
                    "command  ",
                    &d.command,
                    w,
                    st_dim(),
                    Style::default(),
                ));
                lines.extend(wrap_labeled(
                    "output   ",
                    &format!("{}/", d.output_dir),
                    w,
                    st_dim(),
                    Style::default(),
                ));
            }
            Work::Learner(l) => {
                lines.extend(wrap_labeled(
                    "kind     ",
                    "model job: calls a model",
                    w,
                    st_dim(),
                    Style::default(),
                ));
                lines.extend(wrap_labeled(
                    "reads    ",
                    &format!(
                        "finished sessions of this project (models {} then {}; last {} days at first)",
                        l.stage1_model, l.stage2_model, l.window_days
                    ),
                    w,
                    st_dim(),
                    Style::default(),
                ));
                lines.extend(wrap_labeled(
                    "writes   ",
                    "only proposals in the Inbox tab; the model has no tools",
                    w,
                    st_dim(),
                    Style::default(),
                ));
            }
        }
        lines.extend(wrap_labeled(
            "budget   ",
            &format!(
                "${:.4} per run, ${:.4} per day (the kit enforces both)",
                j.budget.per_run_usd, j.budget.per_day_usd
            ),
            w,
            st_dim(),
            Style::default(),
        ));
        if let Some(r) = self.auto.last_run(&j.id) {
            let style = if r.status == "failed" {
                st_err()
            } else {
                Style::default()
            };
            lines.extend(wrap_labeled(
                "last run ",
                &format!(
                    "{} {} ${:.4}{}: {}",
                    r.started,
                    r.status,
                    r.cost_usd,
                    if r.cost_estimated { " (estimate)" } else { "" },
                    r.message
                ),
                w,
                st_dim(),
                style,
            ));
        }
        let h = detail.height as usize;
        if lines.len() > h {
            lines.truncate(h.saturating_sub(1));
            lines.push(Line::styled("\u{2026}", st_dim()));
        }
        f.render_widget(Paragraph::new(lines), detail);
    }

    /// Draws the Inbox tab: pending proposals first, then applied ones, with any staged action.
    pub(super) fn draw_inbox(&mut self, f: &mut Frame, area: Rect) {
        self.auto_load();
        let items: Vec<Item> = self.auto.visible_items().into_iter().cloned().collect();
        let n = items.len();
        let sel = self.sel[9].min(n.saturating_sub(1));
        let pending = items.iter().filter(|i| i.status == "pending").count();
        let title = Line::from(vec![
            Span::styled(" Inbox ", st_bold()),
            Span::styled(
                format!(
                    " {pending} waiting  row {}/{n} ",
                    if n == 0 { 0 } else { sel + 1 }
                ),
                st_dim(),
            ),
        ]);
        let block = panel(title);
        let inner = block.inner(area);
        f.render_widget(block, area);
        if n == 0 {
            f.render_widget(
                Paragraph::new(vec![
                    Line::from(""),
                    Line::styled("  Nothing is waiting.", st_dim()),
                    Line::styled("  The learner puts proposals here after it reads your sessions (Jobs tab, r runs it).", st_dim()),
                ]),
                inner,
            );
            return;
        }
        let rows: Vec<Row> = items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let is_sel = i == sel;
                let st = |x: Style| if is_sel { Style::default() } else { x };
                let act = self.auto.inbox_acts.get(&it.id).copied();
                let mark = match act {
                    Some(InboxAct::Apply) => "[+]",
                    Some(InboxAct::Reject) => "[-]",
                    Some(InboxAct::Done) => "[d]",
                    Some(InboxAct::Forget) => "[f]",
                    None if it.status == "applied" => "[x]",
                    None => "[ ]",
                };
                let mark_style = if act.is_some() {
                    st_pend()
                } else if it.status == "applied" {
                    st_on()
                } else {
                    st_dim()
                };
                let first = it.headline();
                Row::new(vec![
                    Cell::from(format!(" {mark}")).style(st(mark_style)),
                    Cell::from(format!("#{}", it.id)),
                    Cell::from(it.kind.clone()).style(st(st_dim())),
                    Cell::from(it.category.clone()).style(st(st_dim())),
                    Cell::from(first).style(st(if act.is_some() {
                        st_pend()
                    } else {
                        Style::default()
                    })),
                ])
            })
            .collect();
        let table_h = ((n + 1) as u16).min((inner.height * 2 / 5).max(2));
        let table_area = Rect {
            height: table_h.min(inner.height),
            ..inner
        };
        let table = Table::new(
            rows,
            [
                Constraint::Length(5),
                Constraint::Length(5),
                Constraint::Length(8),
                Constraint::Length(16),
                Constraint::Min(8),
            ],
        )
        .column_spacing(1)
        .header(Row::new(["", "#", "Kind", "Where", "Proposal"]).style(st_head()))
        .row_highlight_style(Style::default().add_modifier(Modifier::REVERSED));
        let mut ts = TableState::default();
        ts.select(Some(sel));
        f.render_stateful_widget(table, table_area, &mut ts);

        let it = items[sel].clone();
        let sep_y = inner.y + table_h;
        if sep_y >= inner.bottom() {
            return;
        }
        let head = format!(" #{} {} ", it.id, it.status);
        let Some(detail) = draw_rule_and_detail(f, area, inner, sep_y, head) else {
            return;
        };
        let w = detail.width as usize;
        let mut lines: Vec<Line> = Vec::new();
        if let Some(a) = self.auto.inbox_acts.get(&it.id) {
            let what = match a {
                InboxAct::Apply => "will be written into its file; w shows the diff",
                InboxAct::Reject => {
                    "will be rejected; the next run is told not to propose it again"
                }
                InboxAct::Done => "will be marked done (you put it in place yourself)",
                InboxAct::Forget => "will be taken out of its file again",
            };
            lines.extend(wrap_labeled("Staged: ", what, w, st_pend(), st_pend()));
        }
        let dest = match kit_core::router::Category::parse(&it.category)
            .and_then(|c| kit_core::router::route(&self.engine.env, c))
        {
            Ok(r) => r.label(),
            Err(e) => format!("not available: {e}"),
        };
        lines.extend(wrap_labeled(
            "where    ",
            &format!("{dest}  ({} {})", it.kind, it.category),
            w,
            st_dim(),
            Style::default(),
        ));
        lines.extend(wrap_labeled(
            "text     ",
            &it.text,
            w,
            st_dim(),
            Style::default(),
        ));
        if !it.why.is_empty() {
            lines.extend(wrap_labeled(
                "why      ",
                &it.why,
                w,
                st_dim(),
                Style::default(),
            ));
        }
        for e in &it.evidence {
            lines.extend(wrap_labeled(
                "you said ",
                &format!("(session {}, turn {}) \"{}\"", e.session, e.turn, e.quote),
                w,
                st_dim(),
                Style::default(),
            ));
        }
        if !it.note.is_empty() {
            lines.extend(wrap_labeled("note     ", &it.note, w, st_dim(), st_warn()));
        }
        let h = detail.height as usize;
        if lines.len() > h {
            lines.truncate(h.saturating_sub(1));
            lines.push(Line::styled("\u{2026}", st_dim()));
        }
        f.render_widget(Paragraph::new(lines), detail);
    }

    /// The detail of a setup row of the Bundles tab (the table above it is drawn by the caller).
    pub(super) fn draw_setup_detail(
        &mut self,
        f: &mut Frame,
        area: Rect,
        inner: Rect,
        table_h: u16,
        i: usize,
    ) {
        let Some(rec) = self.auto.setups.get(i).cloned() else {
            return;
        };
        let sep_y = inner.y + table_h;
        if sep_y >= inner.bottom() {
            return;
        }
        let id = rec["id"].as_str().unwrap_or("").to_string();
        let head = format!(" setup {id} {} ", rec["version"].as_str().unwrap_or(""));
        let Some(detail) = draw_rule_and_detail(f, area, inner, sep_y, head) else {
            return;
        };
        let w = detail.width as usize;
        let mut lines: Vec<Line> = Vec::new();
        match self.auto.setup_staged(&id) {
            Some(SetupAct::Remove) => lines.extend(wrap_labeled(
                "Staged: ",
                "will be removed: its hook lines, exclude lines and job files go; text you changed inside a block is kept; approved lessons stay. w lists everything first",
                w,
                st_pend(),
                st_pend(),
            )),
            Some(SetupAct::Update(_, file)) => lines.extend(wrap_labeled("Staged: ", &format!("will be updated from {file}; w shows the diff"), w, st_pend(), st_pend())),
            None => {}
        }
        if let Some(d) = rec["description"].as_str().filter(|d| !d.is_empty()) {
            lines.extend(wrap(d, w).into_iter().map(Line::from));
        }
        for a in rec["artifacts"].as_array().cloned().unwrap_or_default() {
            let k = a["kind"].as_str().unwrap_or("");
            let what = match k {
                "block" => format!(
                    "note block {} in {}",
                    a["block"].as_str().unwrap_or(""),
                    a["file"].as_str().unwrap_or("")
                ),
                "exclude" => format!(
                    "exclude line {} in {}",
                    a["line"].as_str().unwrap_or(""),
                    a["file"].as_str().unwrap_or("")
                ),
                "git-hook" => format!(
                    "git hook {} in {}",
                    a["event"].as_str().unwrap_or(""),
                    a["file"].as_str().unwrap_or("")
                ),
                "job" => format!("job {} (Jobs tab)", a["job"].as_str().unwrap_or("")),
                "schedule-record" => format!(
                    "scheduled task {:?} in the Claude Desktop app (only removable there)",
                    a["name"].as_str().unwrap_or("")
                ),
                _ => k.to_string(),
            };
            lines.extend(wrap_labeled("  ", &what, w, st_dim(), Style::default()));
        }
        let h = detail.height as usize;
        if lines.len() > h {
            lines.truncate(h.saturating_sub(1));
            lines.push(Line::styled("\u{2026}", st_dim()));
        }
        f.render_widget(Paragraph::new(lines), detail);
    }

    /// The history of one job over the whole body (any key closes it).
    pub(super) fn draw_history(&mut self, f: &mut Frame, area: Rect, id: &str) {
        self.auto_load();
        let mut runs: Vec<&jobrun::RunRecord> =
            self.auto.runs.iter().filter(|r| r.job == id).collect();
        runs.reverse();
        let total: f64 = runs.iter().map(|r| r.cost_usd).sum::<f64>() + 0.0;
        let today = kit_core::timeutil::day(kit_core::timeutil::now_secs());
        let today_total: f64 = runs
            .iter()
            .filter(|r| r.started.starts_with(&today))
            .map(|r| r.cost_usd)
            .sum::<f64>()
            + 0.0;
        let title = Line::from(vec![
            Span::styled(format!(" History: {id} "), st_bold()),
            Span::styled(
                format!(
                    " {} run(s), ${total:.4} in all, today ${today_total:.4} ",
                    runs.len()
                ),
                st_dim(),
            ),
        ]);
        let w = (area.width as usize).saturating_sub(4);
        let mut lines: Vec<Line> = Vec::new();
        if runs.is_empty() {
            lines.push(Line::styled(
                "no runs yet. In the Jobs tab, r stages one, w shows what it reads, y starts it.",
                st_dim(),
            ));
        }
        for r in runs {
            let st = match r.status.as_str() {
                "ok" => st_on(),
                "failed" => st_err(),
                "stopped" | "skipped" => st_warn(),
                _ => st_dim(),
            };
            lines.push(Line::from(vec![
                Span::raw(format!("{}  {:<6} ", r.started, r.trigger)),
                Span::styled(format!("{:<8}", r.status), st),
                Span::raw(format!(" ${:.4}  ", r.cost_usd)),
            ]));
            for l in wrap(&r.message, w.saturating_sub(4)) {
                lines.push(Line::from(format!("    {l}")));
            }
            for wn in &r.warnings {
                for (k, l) in wrap(wn, w.saturating_sub(14)).into_iter().enumerate() {
                    lines.push(Line::from(vec![
                        Span::styled(
                            if k == 0 {
                                "    warning: "
                            } else {
                                "             "
                            }
                            .to_string(),
                            st_warn(),
                        ),
                        Span::raw(l),
                    ]));
                }
            }
            if let Some(d) = r.details.as_object().filter(|d| !d.is_empty()) {
                let s: Vec<String> = d.iter().map(|(k, v)| format!("{k}={v}")).collect();
                for l in wrap(&s.join(" "), w.saturating_sub(4)) {
                    lines.push(Line::styled(format!("    {l}"), st_dim()));
                }
            }
        }
        f.render_widget(Clear, area);
        f.render_widget(
            Paragraph::new(lines)
                .wrap(Wrap { trim: false })
                .scroll((self.auto.history_scroll, 0))
                .block(panel(title).padding(Padding::horizontal(1))),
            area,
        );
    }
}
