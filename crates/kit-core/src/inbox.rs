//! The inbox: proposals waiting for the user. Nothing here writes a lesson into a file; it only
//! remembers proposals and what the user decided. Writing goes through the engine
//! (`Op::LessonApply`).
//!
//! Rules:
//! - at most `MAX_PENDING` items wait at once: when that many are waiting, a run does not ask
//!   the merge model for more;
//! - an item waits `EXPIRE_DAYS` days, then it is `expired` (not `rejected`: nobody said no);
//! - what the user rejected is shown to the next merge call so the same idea does not return.
use crate::error::{KitError, Result};
use crate::jobs;
use crate::paths::Env;
use crate::timeutil;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// Pending proposals at which a run skips the merge call; one run can still add several past it.
pub const MAX_PENDING: usize = 5;
/// Days a pending proposal waits for a decision before it expires.
pub const EXPIRE_DAYS: i64 = 14;

/// A quote from a past session that supports a proposal.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Evidence {
    /// Id of the session the quote comes from.
    pub session: String,
    /// Turn number in that session where the quote is.
    pub turn: usize,
    /// The quoted text: word for word from a user turn; spacing and Unicode form may differ.
    pub quote: String,
}

/// A proposal for a lesson, with its status and what the user decided about it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Item {
    /// Number of the item, used by the inbox commands to act on it.
    pub id: u64,
    /// `pending`, `applied`, `done` (done by hand), `rejected`, `expired`, `outdated`
    pub status: String,
    /// `add`, `replace`, `remove`
    pub kind: String,
    /// Router category name.
    pub category: String,
    /// The lesson text to write; empty for a removal.
    pub text: String,
    /// The reason the merge step gave for the proposal.
    #[serde(default)]
    pub why: String,
    /// For `replace` and `remove`: the id of the kit-owned block it acts on (`item-<n>`).
    #[serde(default)]
    pub block: Option<String>,
    /// Code-area proposals: the folder of the project the lesson is about.
    #[serde(default)]
    pub area: Option<String>,
    /// The past sessions and quotes that back the proposal.
    pub evidence: Vec<Evidence>,
    /// Name of the learn job that made the proposal, e.g. `daily-learn`.
    #[serde(default)]
    pub job: String,
    /// When the proposal was made, as an ISO timestamp.
    pub created: String,
    /// When it was decided or expired (ISO timestamp); unset while pending.
    #[serde(default)]
    pub decided: Option<String>,
    /// The user's reason when they rejected it, or what happened to it.
    #[serde(default)]
    pub note: String,
    /// The block id written when it was applied.
    #[serde(default)]
    pub applied_block: Option<String>,
}

/// The inbox file as stored on disk: the next free id and all items.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct File {
    /// The id the next new item gets.
    next_id: u64,
    /// All items, oldest first, whatever their status: pending, decided or expired.
    items: Vec<Item>,
}

/// The inbox file under the kit's state folder.
pub fn path(env: &Env) -> PathBuf {
    jobs::state_root(env).join("inbox.json")
}

/// The lock file that keeps two processes from editing the inbox at once.
fn lock_path(env: &Env) -> PathBuf {
    jobs::state_root(env).join("inbox.lock")
}

/// Run `f` with the inbox file locked (waits up to about two seconds).
fn with_lock<T>(env: &Env, f: impl FnOnce() -> Result<T>) -> Result<T> {
    let lp = lock_path(env);
    if let Some(d) = lp.parent() {
        fs::create_dir_all(d).map_err(|e| KitError::io(d, e))?;
    }
    let lf = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lp)
        .map_err(|e| KitError::io(&lp, e))?;
    for _ in 0..200 {
        match lf.try_lock() {
            Ok(()) => return f(),
            Err(std::fs::TryLockError::WouldBlock) => {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(KitError::io(&lp, e)),
        }
    }
    Err(KitError::Conflict(
        "the inbox is in use by another kanban-kit process; try again in a moment".into(),
    ))
}

/// Read the inbox file; a missing file counts as an empty inbox.
fn read_file(env: &Env) -> Result<File> {
    let p = path(env);
    match fs::read_to_string(&p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(File {
            next_id: 1,
            items: Vec::new(),
        }),
        Err(e) => Err(KitError::io(&p, e)),
        Ok(t) => {
            let mut f: File = serde_json::from_str(&t).map_err(|e| {
                KitError::User(format!(
                    "{}: not a valid inbox file ({e}). Fix it by hand or move it away: the proposals in it are not lost until you delete the file",
                    p.display()
                ))
            })?;
            if f.next_id == 0 {
                f.next_id = f.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
            }
            Ok(f)
        }
    }
}

/// Write the inbox file through a temp file, so a crash leaves the old one.
fn write_file(env: &Env, f: &File) -> Result<()> {
    let p = path(env);
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| KitError::io(d, e))?;
    }
    let tmp = p.with_extension("json.tmp");
    let mut s = serde_json::to_string_pretty(f).expect("inbox is plain data");
    s.push('\n');
    fs::write(&tmp, s).map_err(|e| KitError::io(&tmp, e))?;
    fs::rename(&tmp, &p).map_err(|e| KitError::io(&p, e))
}

/// Mark pending items older than EXPIRE_DAYS as expired; returns how many changed.
fn expire(f: &mut File, now: i64) -> usize {
    let mut n = 0;
    for it in &mut f.items {
        if it.status == "pending" {
            if let Some(t) = timeutil::parse_iso(&it.created) {
                if now - t > EXPIRE_DAYS * 86400 {
                    it.status = "expired".into();
                    it.decided = Some(timeutil::iso(now));
                    it.note = format!("nobody decided in {EXPIRE_DAYS} days");
                    n += 1;
                }
            }
        }
    }
    n
}

/// All items, oldest first. Items that waited too long become `expired` first.
pub fn list(env: &Env) -> Result<Vec<Item>> {
    if !path(env).exists() {
        return Ok(Vec::new());
    }
    with_lock(env, || {
        let mut f = read_file(env)?;
        if expire(&mut f, timeutil::now_secs()) > 0 {
            write_file(env, &f)?;
        }
        Ok(f.items)
    })
}

/// The item with this id, or an error when there is none.
pub fn get(env: &Env, id: u64) -> Result<Item> {
    list(env)?.into_iter().find(|i| i.id == id).ok_or_else(|| {
        KitError::User(format!(
            "no inbox item {id}: `kanban-kit inbox list` shows them"
        ))
    })
}

/// How many items are pending; 0 when the inbox cannot be read.
pub fn pending_count(env: &Env) -> usize {
    list(env)
        .map(|l| l.iter().filter(|i| i.status == "pending").count())
        .unwrap_or(0)
}

/// A proposal as the merge step produced it, before it has an id.
pub struct NewItem {
    /// `add`, `replace` or `remove`.
    pub kind: String,
    /// Router category name the lesson is filed under.
    pub category: String,
    /// The lesson text.
    pub text: String,
    /// The reason the merge step gave.
    pub why: String,
    /// For `replace` and `remove`: the id of the block it acts on.
    pub block: Option<String>,
    /// Code-area proposals: the project folder the lesson is about.
    pub area: Option<String>,
    /// The quotes that back the proposal.
    pub evidence: Vec<Evidence>,
    /// Name of the learn job that made the proposal.
    pub job: String,
}

/// Queue new proposals as pending items; returns their new ids.
pub fn add(env: &Env, new: Vec<NewItem>) -> Result<Vec<u64>> {
    if new.is_empty() {
        return Ok(Vec::new());
    }
    with_lock(env, || {
        let mut f = read_file(env)?;
        let now = timeutil::iso(timeutil::now_secs());
        let mut ids = Vec::new();
        for n in new {
            let id = f.next_id;
            f.next_id += 1;
            f.items.push(Item {
                id,
                status: "pending".into(),
                kind: n.kind,
                category: n.category,
                text: n.text,
                why: n.why,
                block: n.block,
                area: n.area,
                evidence: n.evidence,
                job: n.job,
                created: now.clone(),
                decided: None,
                note: String::new(),
                applied_block: None,
            });
            ids.push(id);
        }
        write_file(env, &f)?;
        Ok(ids)
    })
}

/// Change one item. `f` gets the item and returns an error to refuse the change.
pub fn update(env: &Env, id: u64, f: impl FnOnce(&mut Item) -> Result<()>) -> Result<Item> {
    with_lock(env, || {
        let mut file = read_file(env)?;
        expire(&mut file, timeutil::now_secs());
        let it = file
            .items
            .iter_mut()
            .find(|i| i.id == id)
            .ok_or_else(|| KitError::User(format!("no inbox item {id}")))?;
        f(it)?;
        let out = it.clone();
        write_file(env, &file)?;
        Ok(out)
    })
}

/// Reject a pending item with a reason; errors if it is no longer pending.
pub fn reject(env: &Env, id: u64, reason: &str) -> Result<Item> {
    update(env, id, |it| {
        if it.status != "pending" {
            return Err(KitError::User(format!(
                "item {id} is {}, not pending: it cannot be rejected",
                it.status
            )));
        }
        it.status = "rejected".into();
        it.decided = Some(timeutil::iso(timeutil::now_secs()));
        it.note = reason.to_string();
        Ok(())
    })
}

/// Replace the text of a pending item; empty text and decided items are refused.
pub fn set_text(env: &Env, id: u64, text: &str) -> Result<Item> {
    if text.trim().is_empty() {
        return Err(KitError::User(
            "the text of a proposal cannot be empty".into(),
        ));
    }
    update(env, id, |it| {
        if it.status != "pending" {
            return Err(KitError::User(format!(
                "item {id} is {}: only a pending item can be edited",
                it.status
            )));
        }
        it.text = text.trim_end().to_string();
        Ok(())
    })
}

/// Recently rejected proposals, newest first (what the next merge call is told not to propose
/// again).
pub fn rejected_recent(env: &Env, limit: usize) -> Vec<Item> {
    let mut v: Vec<Item> = list(env)
        .unwrap_or_default()
        .into_iter()
        .filter(|i| i.status == "rejected")
        .collect();
    v.reverse();
    v.truncate(limit);
    v
}

impl Item {
    /// The first line of the proposal for a list; a removal has no text, so it says what goes.
    pub fn headline(&self) -> String {
        let first = self.text.lines().next().unwrap_or("").to_string();
        match (&self.block, first.is_empty()) {
            (Some(b), true) => format!("{} block {b}", self.kind),
            _ => first,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> (tempfile::TempDir, Env) {
        let d = tempfile::tempdir().unwrap();
        let env = Env::new(d.path().join("home"), d.path());
        fs::create_dir_all(env.home.join(".claude")).unwrap();
        (d, env)
    }

    fn new(text: &str) -> NewItem {
        NewItem {
            kind: "add".into(),
            category: "personal-project".into(),
            text: text.into(),
            why: "w".into(),
            block: None,
            area: None,
            evidence: vec![Evidence {
                session: "s1".into(),
                turn: 3,
                quote: "q".into(),
            }],
            job: "j".into(),
        }
    }

    #[test]
    fn items_get_numbers_and_survive_a_reload() {
        let (_d, env) = env();
        assert_eq!(add(&env, vec![new("a"), new("b")]).unwrap(), [1, 2]);
        assert_eq!(add(&env, vec![new("c")]).unwrap(), [3]);
        let l = list(&env).unwrap();
        assert_eq!(l.len(), 3);
        assert_eq!(l[2].text, "c");
        assert_eq!(pending_count(&env), 3);
        assert!(get(&env, 9).is_err());
    }

    #[test]
    fn rejected_items_are_remembered_and_cannot_be_rejected_twice() {
        let (_d, env) = env();
        add(&env, vec![new("a")]).unwrap();
        reject(&env, 1, "too vague").unwrap();
        assert_eq!(rejected_recent(&env, 5)[0].note, "too vague");
        assert!(reject(&env, 1, "again").is_err());
        assert_eq!(pending_count(&env), 0);
    }

    #[test]
    fn an_item_that_waits_too_long_is_expired_not_rejected() {
        let (_d, env) = env();
        add(&env, vec![new("old")]).unwrap();
        // age it by rewriting its creation time
        let mut f = read_file(&env).unwrap();
        f.items[0].created = timeutil::iso(timeutil::now_secs() - 15 * 86400);
        write_file(&env, &f).unwrap();
        let l = list(&env).unwrap();
        assert_eq!(l[0].status, "expired");
        assert!(rejected_recent(&env, 5).is_empty());
        assert_eq!(pending_count(&env), 0);
    }

    #[test]
    fn edit_changes_only_pending_text() {
        let (_d, env) = env();
        add(&env, vec![new("a")]).unwrap();
        assert_eq!(set_text(&env, 1, "better\n").unwrap().text, "better");
        assert!(set_text(&env, 1, "  ").is_err());
        reject(&env, 1, "").unwrap();
        assert!(set_text(&env, 1, "x").is_err());
    }
}
