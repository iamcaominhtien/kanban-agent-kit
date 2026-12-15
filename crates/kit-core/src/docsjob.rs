//! The documents job: files that changed since a checkpoint commit are converted by an external
//! tool (for example `kakemono convert FILE -o OUT.md`) whose command line the user approved.
//!
//! What it promises:
//! - only changed files are converted (unchanged sources are skipped by their hash);
//! - a rename moves the converted file and the manifest entry (it is not delete plus add);
//! - a deletion removes the converted file and marks the manifest entry `deleted`;
//! - the manifest keeps, for every source: path, source hash, tool version, converted hash;
//! - a failing converter never fails the commit: the run is logged and the checkpoint stays so
//!   the next run tries again.
use crate::error::{KitError, Result};
use crate::gitx;
use crate::jobrun::{self, RunRecord};
use crate::jobs::{DocsSpec, JobSpec};
use crate::paths::Env;
use crate::timeutil;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The git empty-tree object: the base that lists every file in the repository.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// The SHA-256 of some bytes, as lower-case hex.
fn sha_bytes(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// Split a command line into words: spaces separate, single or double quotes group.
pub fn split_command(s: &str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut has = false;
    let mut quote: Option<char> = None;
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '\'') | (None, '"') => {
                quote = Some(c);
                has = true;
            }
            (None, c) if c.is_whitespace() => {
                if has || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if quote.is_some() {
        return Err(KitError::User(format!(
            "command {s:?}: a quote is not closed"
        )));
    }
    if has || !cur.is_empty() {
        out.push(cur);
    }
    if out.is_empty() {
        return Err(KitError::User("the command is empty".into()));
    }
    Ok(out)
}

/// Run a command for at most `secs` seconds; code -1 and a note when it times out.
fn run_timeout(mut cmd: Command, secs: u64) -> std::io::Result<(i32, String, Vec<u8>)> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn()?;
    let start = Instant::now();
    loop {
        if let Some(st) = child.try_wait()? {
            let out = child.wait_with_output()?;
            return Ok((
                st.code().unwrap_or(-1),
                String::from_utf8_lossy(&out.stderr).into_owned(),
                out.stdout,
            ));
        }
        if start.elapsed() > Duration::from_secs(secs) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok((-1, format!("timed out after {secs} s"), Vec::new()));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// How many files one run converted, renamed, deleted, skipped or failed.
#[derive(Default, Debug)]
pub struct Counts {
    /// Files converted by the tool in this run.
    pub converted: u32,
    /// Converted files moved to their new name.
    pub renamed: u32,
    /// Converted files removed because their source was deleted.
    pub deleted: u32,
    /// Sources whose content did not change, so they were not converted again.
    pub unchanged: u32,
    /// Files the tool could not read or convert in this run.
    pub failed: u32,
    /// Changes left out, such as files outside the folders or extensions the job reads.
    pub skipped: u32,
}

/// One changed path from `git diff --name-status`.
struct Entry {
    /// The git status letter: A, M, D, R or C.
    status: char,
    /// The similarity score git reports for a rename or copy; 0 otherwise.
    score: u32,
    /// The old path of a rename or copy; None for other changes.
    old: Option<String>,
    /// The path in the new tree, which is the new name for a rename.
    path: String,
}

/// Parse the NUL-separated output of `git diff --name-status -z` into entries.
fn parse_diff(raw: &str) -> Vec<Entry> {
    let mut toks = raw.split('\0').filter(|t| !t.is_empty());
    let mut out = Vec::new();
    while let Some(st) = toks.next() {
        let c = st.chars().next().unwrap_or('?');
        let score: u32 = st[1..].parse().unwrap_or(0);
        match c {
            'R' | 'C' => {
                let (Some(a), Some(b)) = (toks.next(), toks.next()) else {
                    break;
                };
                out.push(Entry {
                    status: c,
                    score,
                    old: Some(a.to_string()),
                    path: b.to_string(),
                });
            }
            _ => {
                let Some(p) = toks.next() else { break };
                out.push(Entry {
                    status: c,
                    score,
                    old: None,
                    path: p.to_string(),
                });
            }
        }
    }
    out
}

/// Whether a path is under one of the job's folders and has one of its extensions.
fn wanted(d: &DocsSpec, path: &str) -> bool {
    let in_folder = d.folders.is_empty()
        || d.folders.iter().any(|f| {
            let f = f.trim_end_matches('/');
            path == f || path.starts_with(&format!("{f}/"))
        });
    let ext_ok = d.extensions.is_empty()
        || Path::new(path)
            .extension()
            .map(|e| {
                d.extensions
                    .iter()
                    .any(|x| x.eq_ignore_ascii_case(&e.to_string_lossy()))
            })
            .unwrap_or(false);
    in_folder && ext_ok
}

/// The manifest file of the job, inside its output folder.
fn manifest_path(repo: &Path, d: &DocsSpec) -> PathBuf {
    repo.join(&d.output_dir).join("manifest.json")
}

/// The manifest entries, or an empty map when the file is missing or unreadable.
fn load_manifest(p: &Path) -> Map<String, Value> {
    fs::read_to_string(p)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("entries").and_then(Value::as_object).cloned())
        .unwrap_or_default()
}

/// Where the converted file of a source goes: worked out from the source path, never read back
/// from the manifest (a manifest in the repository can be edited by anyone who can commit).
fn conv_rel(d: &DocsSpec, rel: &str) -> String {
    format!("{}/{rel}.md", d.output_dir.trim_end_matches('/'))
}

/// Write the manifest atomically, refusing to replace a file that is not the kit's.
fn save_manifest(p: &Path, entries: &Map<String, Value>) -> Result<()> {
    // a file of the user's with the same name is not ours to replace
    if let Ok(t) = fs::read_to_string(p) {
        let ours = serde_json::from_str::<Value>(&t)
            .ok()
            .is_some_and(|v| v["entries"].is_object() && v["version"] == 1);
        if !ours {
            return Err(KitError::User(format!(
                "{} exists and is not the manifest of this kit: the job will not replace it. Choose another output_dir",
                p.display()
            )));
        }
    }
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| KitError::io(d, e))?;
    }
    let v = json!({ "version": 1, "entries": entries });
    let tmp = p.with_extension("json.tmp");
    let mut s = serde_json::to_string_pretty(&v).unwrap_or_default();
    s.push('\n');
    fs::write(&tmp, s).map_err(|e| KitError::io(&tmp, e))?;
    fs::rename(&tmp, p).map_err(|e| KitError::io(p, e))
}

/// The first line of the converter's version output, or unknown.
fn tool_version(argv0: &str) -> String {
    let mut c = Command::new(argv0);
    c.arg("--version");
    match run_timeout(c, 10) {
        Ok((0, _, out)) => String::from_utf8_lossy(&out)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string(),
        _ => "unknown".to_string(),
    }
}

/// Record a failed conversion in the manifest entries, with the reason.
fn fail_entry(
    entries: &mut Map<String, Value>,
    rel: &str,
    src_sha: &str,
    tool: &str,
    reason: &str,
) {
    entries.insert(
        rel.to_string(),
        json!({
            "path": rel, "status": "failed", "reason": reason, "hash_algorithm": "sha256",
            "source_sha": src_sha, "tool_version": tool, "deleted": false,
            "failed_at": timeutil::iso(timeutil::now_secs()),
        }),
    );
}

/// Convert one changed source file and record the result in the manifest entries.
fn convert_one(
    d: &DocsSpec,
    repo: &Path,
    rel: &str,
    tool: &str,
    rec: &mut RunRecord,
    counts: &mut Counts,
    entries: &mut Map<String, Value>,
) {
    let input = repo.join(rel);
    let output = repo.join(&d.output_dir).join(format!("{rel}.md"));
    let bytes = match fs::read(&input) {
        Ok(b) => b,
        Err(e) => {
            counts.failed += 1;
            rec.warnings
                .push(format!("{rel}: cannot read the source ({e})"));
            return;
        }
    };
    let src_sha = sha_bytes(&bytes);
    if let Some(old) = entries.get(rel) {
        if old["source_sha"] == src_sha.as_str()
            && old["status"] != "failed"
            && !old["deleted"].as_bool().unwrap_or(false)
            && output.exists()
        {
            counts.unchanged += 1;
            return;
        }
    }
    if let Some(dir) = output.parent() {
        if let Err(e) = fs::create_dir_all(dir) {
            counts.failed += 1;
            rec.warnings
                .push(format!("{rel}: cannot create {} ({e})", dir.display()));
            return;
        }
    }
    let words = match split_command(&d.command) {
        Ok(w) => w,
        Err(e) => {
            counts.failed += 1;
            rec.warnings.push(format!("{rel}: {e}"));
            return;
        }
    };
    let _ = fs::remove_file(&output);
    // absolute paths: a name that starts with '-' cannot be read as an option
    let args: Vec<String> = words
        .iter()
        .map(|w| {
            w.replace("{input}", &input.to_string_lossy())
                .replace("{output}", &output.to_string_lossy())
        })
        .collect();
    let mut cmd = Command::new(&args[0]);
    cmd.args(&args[1..]).current_dir(repo);
    match run_timeout(cmd, 600) {
        Ok((0, _, _)) => {}
        Ok((code, err, _)) => {
            counts.failed += 1;
            let first = err.lines().next().unwrap_or("").trim();
            let reason = format!(
                "the converter exited with {code}{}",
                if first.is_empty() {
                    String::new()
                } else {
                    format!(": {}", first.chars().take(200).collect::<String>())
                }
            );
            rec.warnings.push(format!("{rel}: {reason}"));
            let _ = fs::remove_file(&output);
            fail_entry(entries, rel, &src_sha, tool, &reason);
            return;
        }
        Err(e) => {
            counts.failed += 1;
            let reason = format!("converter not found or could not start: {} ({e})", args[0]);
            rec.warnings.push(format!("{rel}: {reason}"));
            fail_entry(entries, rel, &src_sha, tool, &reason);
            return;
        }
    }
    let out_bytes = fs::read(&output).unwrap_or_default();
    if out_bytes.is_empty() {
        counts.failed += 1;
        rec.warnings
            .push(format!("{rel}: the converter wrote no output"));
        let _ = fs::remove_file(&output);
        fail_entry(
            entries,
            rel,
            &src_sha,
            tool,
            "the converter wrote no output",
        );
        return;
    }
    counts.converted += 1;
    entries.insert(
        rel.to_string(),
        json!({
            "path": rel, "status": "ok", "hash_algorithm": "sha256",
            "source_sha": src_sha, "tool_version": tool, "converted_sha": sha_bytes(&out_bytes),
            "converted": conv_rel(d, rel),
            "converted_at": timeutil::iso(timeutil::now_secs()), "deleted": false,
        }),
    );
}

/// Called by the hook, inside the commit that fired it: with no checkpoint and no baseline yet,
/// remember the commit before this one, so the run (which starts a moment later and may see
/// newer commits) converts everything since.
pub fn note_baseline(env: &Env, job: &JobSpec, d: &DocsSpec) {
    let repo = d.repo.canonicalize().unwrap_or_else(|_| d.repo.clone());
    let mut state = jobrun::load_state(env, &job.id);
    if state["checkpoint"].as_str().is_some_and(|c| !c.is_empty())
        || state["baseline"].as_str().is_some()
    {
        return;
    }
    let base = gitx::git(&repo, &["rev-parse", "--verify", "-q", "HEAD^"])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| EMPTY_TREE.to_string());
    state["baseline"] = json!(base);
    let _ = jobrun::save_state(env, &job.id, &state);
}

/// One pass: convert what changed between the checkpoint and HEAD. Returns whether it should
/// run again (HEAD moved or a trigger came in meanwhile).
pub fn run_pass(
    env: &Env,
    job: &JobSpec,
    d: &DocsSpec,
    since: Option<&str>,
    all: bool,
    rec: &mut RunRecord,
    counts: &mut Counts,
) -> Result<bool> {
    let repo = d.repo.canonicalize().unwrap_or_else(|_| d.repo.clone());
    let Some(head) = gitx::head(&repo) else {
        rec.warnings
            .push("the repository has no commit yet: nothing to convert".into());
        return Ok(false);
    };
    let mut state = jobrun::load_state(env, &job.id);
    let base: String = if all {
        EMPTY_TREE.to_string()
    } else if let Some(s) = since {
        s.to_string()
    } else if let Some(c) = state["checkpoint"]
        .as_str()
        .filter(|c| {
            gitx::git(&repo, &["cat-file", "-e", &format!("{c}^{{commit}}")]).is_some()
                || c.is_empty()
        })
        .filter(|c| !c.is_empty())
    {
        c.to_string()
    } else if rec.trigger == "manual" {
        // the first run by hand is the initial sync: every matching file
        EMPTY_TREE.to_string()
    } else if let Some(b) = state["baseline"].as_str().filter(|b| {
        *b == EMPTY_TREE
            || gitx::git(&repo, &["cat-file", "-e", &format!("{b}^{{commit}}")]).is_some()
    }) {
        // the commit before the first one a hook announced: a run that starts late, after
        // more commits, still converts all of them
        b.to_string()
    } else if gitx::git(&repo, &["rev-parse", "--verify", "-q", "HEAD^"]).is_some() {
        "HEAD^".to_string()
    } else {
        EMPTY_TREE.to_string()
    };
    if base == head {
        return Ok(false);
    }
    let raw = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["diff", "--name-status", "-z", "-M", &base, &head, "--"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| KitError::Io(format!("git: {e}")))?;
    if !raw.status.success() {
        return Err(KitError::Io(format!(
            "git diff {base} {head} failed: {}",
            String::from_utf8_lossy(&raw.stderr).trim()
        )));
    }
    let entries_in = parse_diff(&String::from_utf8_lossy(&raw.stdout));
    let mp = manifest_path(&repo, d);
    let mut entries = load_manifest(&mp);
    let mut tool: Option<String> = None;
    let words = split_command(&d.command)?;
    let tool_of = |t: &mut Option<String>| -> String {
        t.get_or_insert_with(|| tool_version(&words[0])).clone()
    };
    let failed_before = counts.failed;
    for e in &entries_in {
        let path = e.path.as_str();
        match e.status {
            'D' => {
                if wanted(d, path) {
                    if let Some(old) = entries.get_mut(path) {
                        let _ = fs::remove_file(repo.join(conv_rel(d, path)));
                        old["deleted"] = json!(true);
                        old["status"] = json!("deleted");
                        old["deleted_at"] = json!(timeutil::iso(timeutil::now_secs()));
                        old["deleted_commit"] = json!(head);
                        counts.deleted += 1;
                    } else {
                        counts.skipped += 1;
                    }
                }
            }
            'R' => {
                let old_path = e.old.as_deref().unwrap_or("");
                let new_ok = wanted(d, path);
                let old_ok = wanted(d, old_path);
                if !new_ok {
                    if old_ok {
                        if let Some(old) = entries.get_mut(old_path) {
                            let _ = fs::remove_file(repo.join(conv_rel(d, old_path)));
                            old["deleted"] = json!(true);
                            counts.deleted += 1;
                        }
                    }
                    continue;
                }
                let moved = e.score == 100
                    && entries
                        .get(old_path)
                        .map(|o| !o["deleted"].as_bool().unwrap_or(false))
                        .unwrap_or(false);
                if moved {
                    let mut ent = entries.remove(old_path).expect("checked");
                    let from = repo.join(conv_rel(d, old_path));
                    let to_rel = conv_rel(d, path);
                    let to = repo.join(&to_rel);
                    if let Some(dir) = to.parent() {
                        let _ = fs::create_dir_all(dir);
                    }
                    if fs::rename(&from, &to).is_ok() {
                        ent["converted"] = json!(to_rel);
                        entries.insert(path.to_string(), ent);
                        counts.renamed += 1;
                        continue;
                    }
                    // the converted file is gone: convert again below
                }
                if old_ok {
                    if let Some(old) = entries.get_mut(old_path) {
                        let _ = fs::remove_file(repo.join(conv_rel(d, old_path)));
                        old["deleted"] = json!(true);
                    }
                }
                let t = tool_of(&mut tool);
                convert_one(d, &repo, path, &t, rec, counts, &mut entries);
            }
            _ => {
                if wanted(d, path) {
                    let t = tool_of(&mut tool);
                    convert_one(d, &repo, path, &t, rec, counts, &mut entries);
                } else {
                    counts.skipped += 1;
                }
            }
        }
    }
    save_manifest(&mp, &entries)?;
    // The checkpoint moves only when every file went through, so a failure is retried. When
    // there was none yet, the range this pass looked at is kept, so the retry sees it too.
    if counts.failed == failed_before {
        state["checkpoint"] = json!(head);
        jobrun::save_state(env, &job.id, &state)?;
    } else if state["checkpoint"]
        .as_str()
        .map(str::is_empty)
        .unwrap_or(true)
    {
        let resolved = if base == EMPTY_TREE {
            "empty-tree".to_string()
        } else {
            gitx::git(
                &repo,
                &["rev-parse", "--verify", "-q", &format!("{base}^{{commit}}")],
            )
            .unwrap_or(base.clone())
        };
        state["checkpoint"] = json!(resolved);
        jobrun::save_state(env, &job.id, &state)?;
    }
    let again = jobrun::pending_path(env, &job.id).exists()
        || gitx::head(&repo).map(|h| h != head).unwrap_or(false);
    Ok(again && counts.failed == failed_before)
}

/// The output folder must stay inside the repository and hold nothing git tracks: the job
/// writes and deletes files there.
fn guard_output_dir(repo: &Path, d: &DocsSpec) -> Result<()> {
    d.validate_paths("docs")?;
    let out = repo.join(&d.output_dir);
    if let (Ok(c), Ok(r)) = (out.canonicalize(), repo.canonicalize()) {
        if !c.starts_with(&r) {
            return Err(KitError::User(format!(
                "{} leads outside the repository ({}): the job will not write there",
                out.display(),
                c.display()
            )));
        }
    }
    let tracked = gitx::git(repo, &["ls-files", "--", &d.output_dir]).unwrap_or_default();
    if !tracked.trim().is_empty() {
        return Err(KitError::User(format!(
            "git tracks files under {}: the job would overwrite or delete them. Choose an output_dir that holds only converted files",
            d.output_dir
        )));
    }
    Ok(())
}

/// Run until nothing is left (a commit that came in during a pass is picked up too).
pub fn run(
    env: &Env,
    job: &JobSpec,
    d: &DocsSpec,
    since: Option<&str>,
    all: bool,
    rec: &mut RunRecord,
) -> Result<Counts> {
    let mut counts = Counts::default();
    let repo = d.repo.canonicalize().unwrap_or_else(|_| d.repo.clone());
    if !gitx::remotes(&repo).is_empty() {
        rec.warnings.push(format!(
            "this repository has a remote: converted documents are written to {} inside it; make sure that folder stays out of git (a setup adds it to .git/info/exclude) and do not push company documents by accident",
            d.output_dir
        ));
    }
    if since.is_some_and(|s| s.starts_with('-')) {
        return Err(KitError::User(
            "--since takes a commit, not an option".into(),
        ));
    }
    guard_output_dir(&repo, d)?;
    let mut first = true;
    for _ in 0..5 {
        let _ = fs::remove_file(jobrun::pending_path(env, &job.id));
        let again = run_pass(
            env,
            job,
            d,
            if first { since } else { None },
            all && first,
            rec,
            &mut counts,
        )?;
        first = false;
        if !again {
            break;
        }
    }
    Ok(counts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_words_respect_quotes() {
        assert_eq!(
            split_command("kakemono convert {input} -o {output}").unwrap(),
            ["kakemono", "convert", "{input}", "-o", "{output}"]
        );
        assert_eq!(
            split_command("tool --name \"a b\" 'c d'").unwrap(),
            ["tool", "--name", "a b", "c d"]
        );
        assert!(split_command("tool \"open").is_err());
        assert!(split_command("   ").is_err());
    }

    #[test]
    fn diff_parsing_handles_renames() {
        let raw = "A\0new.pdf\0R100\0old.pdf\0moved.pdf\0D\0gone.pdf\0M\0edit.pdf\0";
        let e = parse_diff(raw);
        assert_eq!(e.len(), 4);
        assert_eq!(e[1].status, 'R');
        assert_eq!(e[1].old.as_deref(), Some("old.pdf"));
        assert_eq!(e[1].path, "moved.pdf");
        assert_eq!(e[1].score, 100);
        assert_eq!(e[2].status, 'D');
    }

    #[test]
    fn wanted_filters_by_folder_and_extension() {
        let d = DocsSpec {
            repo: "/r".into(),
            folders: vec!["docs".into()],
            extensions: vec!["pdf".into()],
            command: "x {input} {output}".into(),
            output_dir: ".kk".into(),
        };
        assert!(wanted(&d, "docs/a.pdf"));
        assert!(wanted(&d, "docs/sub/b.PDF"));
        assert!(!wanted(&d, "docs/a.txt"));
        assert!(!wanted(&d, "other/a.pdf"));
        assert!(!wanted(&d, "docsx/a.pdf"));
    }
}
