//! A lesson the user approved: written as a marked block in the file the router chose, and
//! recorded under `lessons` in the manifest, apart from the setup that proposed it. Removing a
//! setup therefore keeps its approved lessons; `LessonRemove` takes one away.
use crate::error::{KitError, Result};
use crate::inbox::Item;
use crate::install::sha_hex;
use crate::plan::{Docs, Kept};
use crate::router::{self, Category, Destination};
use crate::setup::{
    add_exclude, add_region, find_region, manifest_value, marker, norm, only_kit_regions,
    remove_region, Look, Removed, Style,
};
use crate::timeutil;
use serde_json::{json, Value};
use std::path::PathBuf;

/// The marker owner for lessons (the `setup=` field of the markers).
pub const OWNER: &str = "inbox";

/// The marker id of the lesson written from proposal item, as item-N.
pub fn block_id(item: u64) -> String {
    format!("item-{item}")
}

/// What to write for one approved proposal: the proposal and the time to record.
#[derive(Clone, Debug)]
pub struct LessonApply {
    /// The proposal to apply, as read from the inbox.
    pub item: Item,
    /// The time written into the record (ISO, UTC). A caller that shows a preview before it
    /// writes fixes it when the proposal is approved, so the preview and the write are the same
    /// text; `None` takes the time of the write.
    pub at: Option<String>,
}

/// A lesson to take out again, named by the number of the proposal it came from.
#[derive(Clone, Debug)]
pub struct LessonRemove {
    /// The number of the proposal the lesson came from.
    pub item: u64,
}

/// The lesson records kept under lessons in the manifest, or none.
pub(crate) fn records(docs: &mut Docs) -> Result<Vec<Value>> {
    let v = manifest_value(docs)?;
    Ok(v.get("lessons")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

/// Stores the lesson records under lessons in the manifest; an empty list removes the key.
pub(crate) fn set_records(docs: &mut Docs, list: Vec<Value>) -> Result<()> {
    let v = manifest_value(docs)?;
    let obj = v.as_object_mut().expect("manifest is an object");
    if list.is_empty() {
        obj.shift_remove("lessons");
    } else {
        obj.insert("lessons".into(), Value::Array(list));
    }
    Ok(())
}

/// The lesson records as the manifest has them now; none when it cannot be read.
pub fn read_records(env: &crate::paths::Env) -> Vec<Value> {
    std::fs::read_to_string(env.manifest())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("lessons").and_then(Value::as_array).cloned())
        .unwrap_or_default()
}

/// The conflict error for a proposal that no longer matches the file it was written for.
fn outdated(item: &Item, why: &str) -> KitError {
    KitError::Conflict(format!(
        "proposal {} is outdated: {why}. It was not applied; run the learner again to get a fresh proposal",
        item.id
    ))
}

/// The text of a kit-written lesson block as it stands in its file now, for showing next to a
/// proposal that would replace or remove it. `None` when the block or its file is gone.
pub fn owned_block_text(env: &crate::paths::Env, block: &str) -> Option<String> {
    let rec = read_records(env)
        .into_iter()
        .find(|r| r["block"] == block)?;
    let file = PathBuf::from(rec["file"].as_str()?);
    let cur = norm(&std::fs::read_to_string(&file).ok()?);
    let begin = marker(Style::Html, "begin", OWNER, "block", block);
    let end = marker(Style::Html, "end", OWNER, "block", block);
    match find_region(&cur, &begin, &end) {
        Look::One(f) => Some(cur[f.body.clone()].trim_end_matches('\n').to_string()),
        _ => None,
    }
}

/// Write (or replace, or remove) one lesson. Returns the block id the lesson now lives in.
pub fn apply(docs: &mut Docs, a: &LessonApply, notes: &mut Vec<String>) -> Result<Option<String>> {
    // the proposal as it is now: it may have been edited, rejected or applied since the caller
    // read it (the CLI asks you first; the other actor does not wait)
    let fresh = crate::inbox::get(docs.env, a.item.id).ok();
    let item = fresh.as_ref().unwrap_or(&a.item);
    if item.status == "applied" {
        return Err(KitError::User(format!(
            "proposal {} is already applied",
            item.id
        )));
    }
    if item.status != "pending" {
        return Err(KitError::User(format!(
            "proposal {} is {}: only a pending proposal can be applied",
            item.id, item.status
        )));
    }
    if item.text.contains("kanban-kit:begin") || item.text.contains("kanban-kit:end") {
        return Err(KitError::User(format!(
            "proposal {}: the text contains the kit's own markers and cannot be written; edit it (`kanban-kit inbox edit {}`) or reject it",
            item.id, item.id
        )));
    }
    let mut recs = records(docs)?;
    let env = docs.env;
    match item.kind.as_str() {
        "add" => {
            let cat = Category::parse(&item.category)?;
            let route = router::route_area(env, cat, item.area.as_deref())?;
            let (file, exclude) = match route.destination {
                Destination::Block { file, exclude } => (file, exclude),
                Destination::Suggestion { place } => {
                    return Err(KitError::User(format!(
                        "proposal {} is a suggestion for {place}: kanban-kit never edits shared files. Put this text there yourself, then run `kanban-kit inbox done {}`:\n{}",
                        item.id, item.id, item.text
                    )))
                }
                Destination::Unsupported { why } => return Err(KitError::User(why)),
            };
            router::guard_write(env, &file)?;
            let mut art = Vec::new();
            if let Some((ex, line)) = exclude {
                add_exclude(docs, OWNER, &ex, &line, notes, &mut art, false)?;
            }
            let bid = block_id(item.id);
            if recs.iter().any(|r| r["block"] == bid.as_str()) {
                return Err(KitError::User(format!(
                    "proposal {} is already applied: its block {bid} is in {}",
                    item.id,
                    file.display()
                )));
            }
            let td = docs.text(&file)?;
            let cur = td.new.clone().unwrap_or_default();
            // a file an earlier lesson already wrote into keeps what that lesson recorded: a
            // file you had (even an empty one) is never deleted, one the kit made is
            let earlier = recs
                .iter()
                .find(|r| r["file"] == file.to_string_lossy().as_ref())
                .and_then(|r| r["file_existed"].as_bool());
            let existed =
                earlier.unwrap_or_else(|| td.orig.is_some() && !only_kit_regions(&cur, false));
            let added = add_region(
                &cur,
                Style::Html,
                OWNER,
                "block",
                &bid,
                &item.text,
                true,
                false,
            )?;
            td.new = Some(added.text);
            recs.retain(|r| r["block"] != bid.as_str());
            recs.push(json!({
                "v": 1, "item": item.id, "block": bid, "file": file.to_string_lossy(),
                "sha": added.body_sha, "prefix": added.prefix, "file_existed": existed,
                "category": item.category, "job": item.job,
                "setup": crate::jobs::load(env, &item.job).ok().and_then(|j| j.setup),
                "applied_at": a.at.clone().unwrap_or_else(|| timeutil::iso(timeutil::now_secs())),
                "exclude": art,
            }));
            set_records(docs, recs)?;
            Ok(Some(bid))
        }
        "replace" | "remove" => {
            let target = item
                .block
                .clone()
                .ok_or_else(|| {
                    KitError::User(format!(
                        "proposal {} changes text you wrote or a shared file: kanban-kit never edits those. Change it yourself, then run `kanban-kit inbox done {}`:\n{}",
                        item.id, item.id, item.text
                    ))
                })?;
            let pos = recs
                .iter()
                .position(|r| r["block"] == target.as_str())
                .ok_or_else(|| outdated(item, &format!("block {target} is not a lesson the kit wrote (human-written lines are only ever suggested, never changed)")))?;
            let rec = recs[pos].clone();
            let file = PathBuf::from(rec["file"].as_str().unwrap_or(""));
            router::guard_write(env, &file)?;
            let td = docs
                .text(&file)
                .map_err(|e| outdated(item, &e.to_string()))?;
            let cur = td
                .new
                .clone()
                .ok_or_else(|| outdated(item, "its file is gone"))?;
            let sha = rec["sha"].as_str().unwrap_or("");
            if item.kind == "remove" {
                match remove_region(
                    &cur,
                    Style::Html,
                    OWNER,
                    "block",
                    &target,
                    sha,
                    rec["prefix"].as_str().unwrap_or(""),
                ) {
                    Removed::Done(t) => {
                        let created = !rec["file_existed"].as_bool().unwrap_or(true);
                        td.new = if created && t.trim().is_empty() {
                            None
                        } else {
                            Some(t)
                        };
                        recs.remove(pos);
                        set_records(docs, recs)?;
                        Ok(None)
                    }
                    Removed::Edited => Err(outdated(
                        item,
                        &format!("you changed the text of block {target} after it was written"),
                    )),
                    Removed::Missing => Err(outdated(
                        item,
                        &format!("block {target} is no longer in the file"),
                    )),
                    Removed::Broken => Err(outdated(
                        item,
                        &format!("the markers of block {target} are damaged"),
                    )),
                }
            } else {
                // replace: same place, new body
                let begin = marker(Style::Html, "begin", OWNER, "block", &target);
                let end = marker(Style::Html, "end", OWNER, "block", &target);
                match find_region(&cur, &begin, &end) {
                    Look::One(f) => {
                        let body = norm(&cur[f.body.clone()]);
                        if sha_hex(body.trim_end_matches('\n')) != sha {
                            return Err(outdated(
                                item,
                                &format!(
                                    "you changed the text of block {target} after it was written"
                                ),
                            ));
                        }
                        let eol = crate::setup::eol_of(&cur);
                        let mut new_body = String::new();
                        for l in norm(&item.text).trim_end_matches('\n').split('\n') {
                            new_body.push_str(l);
                            new_body.push_str(eol);
                        }
                        let mut t = String::new();
                        t.push_str(&cur[..f.body.start]);
                        t.push_str(&new_body);
                        t.push_str(&cur[f.body.end..]);
                        td.new = Some(t);
                        recs[pos]["sha"] = json!(sha_hex(norm(&item.text).trim_end_matches('\n')));
                        recs[pos]["replaced_by_item"] = json!(item.id);
                        set_records(docs, recs)?;
                        Ok(Some(target))
                    }
                    Look::None => Err(outdated(
                        item,
                        &format!("block {target} is no longer in the file"),
                    )),
                    Look::Broken => Err(outdated(
                        item,
                        &format!("the markers of block {target} are damaged"),
                    )),
                }
            }
        }
        other => Err(KitError::User(format!(
            "proposal {}: unknown kind {other:?}",
            item.id
        ))),
    }
}

/// Take one approved lesson out of its file.
pub fn remove(
    docs: &mut Docs,
    r: &LessonRemove,
    notes: &mut Vec<String>,
    kept: &mut Vec<Kept>,
) -> Result<()> {
    let mut recs = records(docs)?;
    let target = block_id(r.item);
    let Some(pos) = recs.iter().position(|x| x["block"] == target.as_str()) else {
        return Err(KitError::User(format!(
            "no approved lesson from proposal {} is recorded",
            r.item
        )));
    };
    let rec = recs.remove(pos);
    let file = PathBuf::from(rec["file"].as_str().unwrap_or(""));
    let td = docs.text(&file)?;
    if let Some(cur) = td.new.clone() {
        match remove_region(
            &cur,
            Style::Html,
            OWNER,
            "block",
            &target,
            rec["sha"].as_str().unwrap_or(""),
            rec["prefix"].as_str().unwrap_or(""),
        ) {
            Removed::Done(t) => {
                let created = !rec["file_existed"].as_bool().unwrap_or(true);
                td.new = if created && t.trim().is_empty() {
                    None
                } else {
                    Some(t)
                };
            }
            Removed::Edited => kept.push(Kept {
                path: file.clone(),
                reason: format!(
                    "kept (edited by you): the lesson {target} stays as it is, with its markers"
                ),
            }),
            Removed::Missing => {}
            Removed::Broken => kept.push(Kept {
                path: file.clone(),
                reason: format!("the markers of {target} are damaged: nothing was removed"),
            }),
        }
    }
    // the exclude lines this lesson added go too, unless another lesson or setup needs them or
    // text of yours stays in the file they hide
    let mut setup_recs = crate::setup::records(docs)?;
    let mut setups_changed = false;
    for a in rec["exclude"].as_array().cloned().unwrap_or_default() {
        let (others, s, _) =
            crate::setup::exclude_handover(&a, setup_recs.as_mut_slice(), recs.as_mut_slice());
        setups_changed |= s;
        crate::setup::drop_exclude(docs, &a, others, notes, kept);
    }
    if setups_changed {
        crate::setup::set_records(docs, setup_recs)?;
    }
    set_records(docs, recs)?;
    Ok(())
}
