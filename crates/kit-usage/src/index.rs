//! The local index: one aggregate per transcript file, updated by byte offset.
//! It holds no prompt text. A transcript Claude Code deletes stays in the index, marked `deleted`.

use crate::transcript::SessionAgg;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Format version of the saved index. Another version is not read: it is kept aside and rebuilt.
pub const INDEX_VERSION: u32 = 11;

/// One transcript file in the index: what was read from it, its size and its project folder.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Entry {
    /// Everything read from the transcript so far: tokens, tools, cost and the read offset.
    pub agg: SessionAgg,
    /// File size in bytes at the last refresh.
    pub size: u64,
    /// True while the file is missing from disk; the entry stays so its usage is kept.
    pub deleted: bool,
    /// For a subagent file: the agent type from `meta.json` (never its description).
    pub agent_type: Option<String>,
    /// For a subagent file: the main session it belongs to (the folder name).
    pub parent_session: Option<String>,
    /// Folder under `projects/` (an encoded path).
    pub project_dir: String,
    /// Fingerprint of the start of the file as read: (hash, bytes hashed). A file replaced by
    /// another of the same size or larger has a different start and is read again from 0.
    #[serde(default)]
    pub head: (u64, u64),
    /// For a subagent file: `finished` from its `meta.json`, when it says.
    #[serde(default)]
    pub finished: Option<bool>,
}

/// FNV-1a hash of a byte slice; stable across runs, unlike the std hasher.
fn fnv_bytes(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf29ce484222325u64, |h, x| {
        (h ^ *x as u64).wrapping_mul(0x100000001b3)
    })
}

/// Hash of the first `len` bytes of a file (None when it cannot be read that far).
pub(crate) fn head_hash(path: &Path, len: u64) -> Option<u64> {
    let mut f = File::open(path).ok()?;
    let mut buf = vec![0u8; len as usize];
    f.read_exact(&mut buf).ok()?;
    Some(fnv_bytes(&buf))
}

/// What a saved index file is, without keeping or changing it.
#[derive(Debug, PartialEq)]
pub enum IndexFile {
    /// No index file exists yet.
    Missing,
    /// A readable index of the current version.
    Ok,
    /// Made by a newer kanban-kit (its format version is given).
    Newer(u32),
    /// Present, but corrupt, unreadable, or of a version this build does not read.
    Unreadable,
}

/// Says what a saved index file is; it reads the file and changes nothing.
pub fn inspect(path: &Path) -> IndexFile {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return IndexFile::Missing,
        Err(_) => return IndexFile::Unreadable, // there, but not readable (permissions): never replaced
    };
    match serde_json::from_slice::<serde_json::Value>(&bytes) {
        Ok(v) => match v.get("version").and_then(|x| x.as_u64()) {
            Some(n) if n as u32 > INDEX_VERSION => IndexFile::Newer(n as u32),
            Some(n)
                if n as u32 == INDEX_VERSION && serde_json::from_slice::<Index>(&bytes).is_ok() =>
            {
                IndexFile::Ok
            }
            _ => IndexFile::Unreadable,
        },
        Err(_) => IndexFile::Unreadable,
    }
}

/// The saved index: one entry per transcript file, keyed by its path.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Index {
    /// Format version (INDEX_VERSION) this index was written with.
    pub version: u32,
    /// The projects folder this index was read from; another folder starts a new index.
    #[serde(default)]
    pub root: String,
    /// Key: path relative to the projects folder.
    pub files: BTreeMap<String, Entry>,
}

/// What a refresh did, so a test can check that a second scan reads only new bytes.
#[derive(Debug, Default, PartialEq)]
pub struct RefreshStats {
    /// Transcript files this refresh looked at.
    pub files_seen: usize,
    /// Transcript files this refresh read new bytes from.
    pub files_changed: usize,
    /// Bytes read from transcripts by this refresh: new bytes, or whole files that were replaced.
    pub bytes_read: u64,
    /// Transcripts that vanished since the last refresh.
    pub files_deleted: usize,
    /// Transcripts that exist but could not be read this time (permissions, a vanished file).
    pub files_unreadable: usize,
    /// Their paths (at most 20), and folders that could not be listed.
    pub unreadable_paths: Vec<String>,
}

impl Index {
    /// How an index names its projects folder: the real path, so `dir` and `dir/` are the same, and
    /// a folder that does not exist yet is named by its nearest existing parent (real path) plus the
    /// rest, so its name does not change once the folder appears.
    pub fn root_key(projects_root: &Path) -> String {
        let mut rest = Vec::new();
        let mut cur = projects_root.to_path_buf();
        loop {
            if let Ok(real) = cur.canonicalize() {
                let mut p = real;
                for part in rest.iter().rev() {
                    p.push(part);
                }
                return p.display().to_string();
            }
            match (cur.file_name().map(|n| n.to_owned()), cur.parent()) {
                (Some(name), Some(parent)) => {
                    rest.push(name);
                    cur = parent.to_path_buf();
                }
                _ => return projects_root.display().to_string(),
            }
        }
    }

    /// Loads the index at path; a missing, corrupt or other-version file gives an empty index.
    pub fn load(path: &Path) -> Index {
        let bytes = std::fs::read(path).ok();
        match bytes
            .as_deref()
            .and_then(|b| serde_json::from_slice::<Index>(b).ok())
        {
            Some(i) if i.version == INDEX_VERSION => i,
            _ => {
                // missing: start empty. Corrupt or from another version: keep the file as `.bad`
                // (every different version once), then rebuild.
                crate::keep_unreadable(path, |_| false);
                Index {
                    version: INDEX_VERSION,
                    root: String::new(),
                    files: BTreeMap::new(),
                }
            }
        }
    }

    /// Atomic write: a temp file in the same folder, then a rename.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        // temp files a killed run left behind (older than a minute, so a running one is spared)
        if let (Some(d), Some(name)) = (path.parent(), path.file_stem().and_then(|n| n.to_str())) {
            if let Ok(rd) = std::fs::read_dir(d) {
                for ent in rd.flatten() {
                    let n = ent.file_name().to_string_lossy().to_string();
                    let stale = ent
                        .metadata()
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .is_some_and(|age| age.as_secs() > 60);
                    // exactly what `save` writes: `<stem>.tmp<pid>`; nothing else in the folder is ours
                    let ours = n.strip_prefix(&format!("{name}.tmp")).is_some_and(|rest| {
                        !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
                    });
                    if ours && stale {
                        let _ = std::fs::remove_file(ent.path());
                    }
                }
            }
        }
        let tmp = path.with_extension(format!("tmp{}", std::process::id()));
        std::fs::write(
            &tmp,
            serde_json::to_vec(self).map_err(std::io::Error::other)?,
        )?;
        std::fs::rename(tmp, path)
    }

    /// Read what is new under `projects_root`. Never writes into it.
    pub fn refresh(&mut self, projects_root: &Path) -> std::io::Result<RefreshStats> {
        self.refresh_with(projects_root, None)
    }

    /// `refresh` that counts the bytes still to read and the bytes read in `progress`, so another
    /// thread can show how far a long first read is. The total is known before the first byte is read.
    pub fn refresh_with(
        &mut self,
        projects_root: &Path,
        progress: Option<&RefreshProgress>,
    ) -> std::io::Result<RefreshStats> {
        let mut st = RefreshStats::default();
        // An index belongs to one projects folder: its history of deleted transcripts is not
        // history of another one, and it is never cleared to make room.
        let root_key = Index::root_key(projects_root);
        if self.root.is_empty() || self.files.is_empty() {
            // an index with no history yet can take any folder
            self.root = root_key;
        } else if self.root != root_key {
            return Err(std::io::Error::other(format!(
                "this index was made from {}, not {root_key}",
                self.root
            )));
        }
        let mut present = std::collections::BTreeSet::new();
        let mut files = Vec::new();
        let mut bad_dirs = Vec::new();
        collect(projects_root, projects_root, 0, &mut files, &mut bad_dirs);
        let summaries = if files
            .iter()
            .any(|(rel, _)| crate::antigravity::is_agy_rel(rel))
        {
            crate::antigravity::load_summaries(projects_root)
        } else {
            BTreeMap::new()
        };
        for d in bad_dirs {
            st.files_unreadable += 1;
            if st.unreadable_paths.len() < 20 {
                st.unreadable_paths.push(d);
            }
        }
        if let Some(p) = progress {
            let pending: u64 = files
                .iter()
                .map(|(rel, abs)| {
                    let size = std::fs::metadata(abs).map(|m| m.len()).unwrap_or(0);
                    match self.files.get(rel) {
                        Some(e) if size >= e.agg.offset => size - e.agg.offset,
                        _ => size,
                    }
                })
                .sum();
            p.total.store(pending, std::sync::atomic::Ordering::SeqCst);
        }
        for (rel, abs) in files {
            st.files_seen += 1;
            present.insert(rel.clone());
            let size = match std::fs::metadata(&abs) {
                Ok(m) => m.len(),
                Err(_) => {
                    st.files_unreadable += 1;
                    if st.unreadable_paths.len() < 20 {
                        st.unreadable_paths.push(abs.display().to_string());
                    }
                    continue;
                }
            };
            let e = self
                .files
                .entry(rel.clone())
                .or_insert_with(|| new_entry(&rel, &abs, &summaries));
            if crate::antigravity::is_agy_rel(&rel) {
                apply_agy_summary(e, &summaries);
            }
            e.deleted = false;
            if size < e.agg.offset {
                *e = new_entry(&rel, &abs, &summaries); // the file shrank or was replaced: read it again
            } else if e.head.1 > 0 && head_hash(&abs, e.head.1).is_some_and(|h| h != e.head.0) {
                // another file of the same size or larger: read it again, and drop what was
                // indexed only once the new one has been read (a vanished file keeps its history)
                let mut fresh = new_entry(&rel, &abs, &summaries);
                if read_new(&abs, &mut fresh.agg).is_ok() {
                    st.bytes_read += fresh.agg.offset;
                    if let Some(p) = progress {
                        p.done
                            .fetch_add(fresh.agg.offset, std::sync::atomic::Ordering::SeqCst);
                    }
                    st.files_changed += 1;
                    let n = fresh.agg.offset.min(4096);
                    if let Some(h) = head_hash(&abs, n) {
                        fresh.head = (h, n);
                    }
                    fresh.size = size;
                    *e = fresh;
                    continue;
                }
                st.files_unreadable += 1;
                if st.unreadable_paths.len() < 20 {
                    st.unreadable_paths.push(abs.display().to_string());
                }
                continue;
            }
            if size > e.agg.offset {
                let before = e.agg.offset;
                if read_new(&abs, &mut e.agg).is_ok() {
                    st.bytes_read += e.agg.offset - before;
                    if let Some(p) = progress {
                        p.done
                            .fetch_add(e.agg.offset - before, std::sync::atomic::Ordering::SeqCst);
                    }
                    st.files_changed += 1;
                    let n = e.agg.offset.min(4096);
                    if let Some(h) = head_hash(&abs, n) {
                        e.head = (h, n);
                    }
                } else {
                    st.files_unreadable += 1;
                    if st.unreadable_paths.len() < 20 {
                        st.unreadable_paths.push(abs.display().to_string());
                    }
                }
            }
            e.size = size;
        }
        for (k, e) in self.files.iter_mut() {
            if !present.contains(k) && !e.deleted {
                e.deleted = true;
                st.files_deleted += 1;
            }
        }
        Ok(st)
    }
}

/// How far a `refresh_with` has come: bytes to read in all and bytes read so far.
#[derive(Debug, Default)]
pub struct RefreshProgress {
    /// Bytes still unread when the refresh began (0 until the files are counted).
    pub total: std::sync::atomic::AtomicU64,
    /// Bytes read so far.
    pub done: std::sync::atomic::AtomicU64,
}

/// Apply optional Antigravity summary metadata (title, project, parent) to an index entry.
fn apply_agy_summary(e: &mut Entry, summaries: &BTreeMap<String, crate::antigravity::SummaryMeta>) {
    let Some(m) = summaries.get(&e.agg.session_id) else {
        return;
    };
    if let Some(t) = &m.title {
        e.agg.title = Some(t.clone());
    }
    if let Some(p) = &m.project_dir {
        e.project_dir = p.clone();
    }
    if let Some(c) = &m.cwd {
        e.agg.cwd = Some(c.clone());
    }
    if let Some(ps) = &m.parent_session {
        e.agg.is_subagent = true;
        e.parent_session = Some(ps.clone());
    }
    if let Some(at) = &m.agent_type {
        e.agent_type = Some(at.clone());
    }
}

/// Makes the entry for the transcript at rel, reading a subagent's meta.json or Antigravity summary.
fn new_entry(
    rel: &str,
    abs: &Path,
    summaries: &BTreeMap<String, crate::antigravity::SummaryMeta>,
) -> Entry {
    if let Some(cid) = crate::antigravity::agy_session_id(rel) {
        let mut e = Entry {
            project_dir: "antigravity".to_string(),
            ..Default::default()
        };
        e.agg.session_id = cid.to_string();
        apply_agy_summary(&mut e, summaries);
        return e;
    }
    let parts: Vec<&str> = rel.split('/').collect();
    let mut e = Entry {
        project_dir: parts.first().copied().unwrap_or("").to_string(),
        ..Default::default()
    };
    if parts.len() < 4 || parts[2] != "subagents" {
        // A main transcript is named after its own session. Its records may start with the
        // parent's (a fork or a resume copies the history), so the name decides, not the first record.
        e.agg.session_id = Path::new(parts.last().copied().unwrap_or(""))
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
    }
    if parts.len() >= 4 && parts[2] == "subagents" {
        e.agg.is_subagent = true;
        e.parent_session = Some(parts[1].to_string());
        // meta.json sits next to the transcript: keep the agent type only.
        let meta = abs.with_extension("meta.json");
        if let Ok(b) = std::fs::read(meta) {
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&b) {
                e.agent_type = v
                    .get("agentType")
                    .and_then(|x| x.as_str())
                    .map(crate::transcript::clean_name);
                e.finished = v.get("finished").and_then(|x| x.as_bool());
            }
        }
    }
    e
}

/// Reads the bytes appended to abs since agg.offset and feeds them into agg.
pub(crate) fn read_new(abs: &Path, agg: &mut SessionAgg) -> std::io::Result<()> {
    let mut f = File::open(abs)?;
    f.seek(SeekFrom::Start(agg.offset))?;
    let mut buf = Vec::new();
    let mut chunk = vec![0u8; 8 << 20];
    loop {
        let n = f.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        let used = agg.feed(&buf);
        buf.drain(..used);
    }
    Ok(())
}

/// Transcripts: `<dir>/<id>.jsonl` and `<dir>/<id>/subagents/agent-*.jsonl`. Symlinks are not followed.
fn collect(
    root: &Path,
    dir: &Path,
    depth: usize,
    out: &mut Vec<(String, PathBuf)>,
    bad: &mut Vec<String>,
) {
    if depth > 4 {
        return;
    }
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) => {
            // the root itself missing is not an error here (callers say so); a folder we cannot list is
            if e.kind() != std::io::ErrorKind::NotFound {
                bad.push(dir.display().to_string());
            }
            return;
        }
    };
    for ent in rd.flatten() {
        let Ok(ft) = ent.file_type() else { continue };
        let p = ent.path();
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            collect(root, &p, depth + 1, out, bad);
        } else if p.extension().is_some_and(|e| e == "jsonl") {
            if let Ok(rel) = p.strip_prefix(root) {
                let rel_s = rel.to_string_lossy().replace('\\', "/");
                if crate::antigravity::is_agy_ignored(&rel_s) {
                    continue;
                }
                out.push((rel_s, p.clone()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn line(id: &str, out: u64) -> String {
        format!(
            r#"{{"type":"assistant","sessionId":"s1","timestamp":"2026-12-13T10:00:00Z","message":{{"id":"{id}","model":"m","content":[],"usage":{{"output_tokens":{out}}}}}}}"#
        ) + "\n"
    }

    #[test]
    fn a_second_scan_reads_only_the_new_bytes_and_deleted_history_stays() {
        let d = tempfile::tempdir().unwrap();
        let proj = d.path().join("projects/-p");
        std::fs::create_dir_all(&proj).unwrap();
        let f = proj.join("s1.jsonl");
        std::fs::write(&f, line("a", 5)).unwrap();
        let root = d.path().join("projects");
        let mut idx = Index {
            version: INDEX_VERSION,
            ..Default::default()
        };
        let s1 = idx.refresh(&root).unwrap();
        assert_eq!(s1.bytes_read, line("a", 5).len() as u64);
        let s2 = idx.refresh(&root).unwrap();
        assert_eq!((s2.bytes_read, s2.files_changed), (0, 0));
        std::fs::OpenOptions::new()
            .append(true)
            .open(&f)
            .unwrap()
            .write_all(line("b", 7).as_bytes())
            .unwrap();
        let s3 = idx.refresh(&root).unwrap();
        assert_eq!(s3.bytes_read, line("b", 7).len() as u64);
        std::fs::remove_file(&f).unwrap();
        let s4 = idx.refresh(&root).unwrap();
        assert_eq!(s4.files_deleted, 1);
        let e = &idx.files["-p/s1.jsonl"];
        assert!(e.deleted);
        assert_eq!(e.agg.models["m"].output, 12);
    }

    #[test]
    fn refresh_with_reports_the_bytes_to_read_before_it_reads_and_the_bytes_read_after() {
        let d = tempfile::tempdir().unwrap();
        let proj = d.path().join("projects/-p");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::write(proj.join("s1.jsonl"), line("a", 5)).unwrap();
        std::fs::write(proj.join("s2.jsonl"), line("b", 6) + &line("c", 7)).unwrap();
        let root = d.path().join("projects");
        let total = (line("a", 5).len() + 2 * line("b", 6).len()) as u64;
        let mut idx = Index {
            version: INDEX_VERSION,
            ..Default::default()
        };
        let p = RefreshProgress::default();
        idx.refresh_with(&root, Some(&p)).unwrap();
        let n = std::sync::atomic::Ordering::SeqCst;
        assert_eq!((p.total.load(n), p.done.load(n)), (total, total));
        // a second read has nothing left to read
        let again = RefreshProgress::default();
        idx.refresh_with(&root, Some(&again)).unwrap();
        assert_eq!((again.total.load(n), again.done.load(n)), (0, 0));
    }

    #[test]
    fn the_index_file_holds_no_prompt_text() {
        let d = tempfile::tempdir().unwrap();
        let proj = d.path().join("projects/-p");
        std::fs::create_dir_all(&proj).unwrap();
        let secret = "CANARY-prompt-text-9f3a";
        let l = format!(r#"{{"type":"user","sessionId":"s1","message":{{"content":"{secret}"}}}}"#)
            + "\n"
            + &format!(
                r#"{{"type":"assistant","sessionId":"s1","message":{{"id":"x","model":"m","content":[{{"type":"text","text":"{secret}"}}],"usage":{{"output_tokens":1}}}}}}"#
            )
            + "\n";
        std::fs::write(proj.join("s1.jsonl"), l).unwrap();
        let mut idx = Index {
            version: INDEX_VERSION,
            ..Default::default()
        };
        idx.refresh(&d.path().join("projects")).unwrap();
        let out = d.path().join("idx.json");
        idx.save(&out).unwrap();
        assert!(!String::from_utf8_lossy(&std::fs::read(out).unwrap()).contains(secret));
    }

    #[test]
    fn a_file_that_shrinks_is_read_again_from_zero() {
        let d = tempfile::tempdir().unwrap();
        let proj = d.path().join("projects/-p");
        std::fs::create_dir_all(&proj).unwrap();
        let f = proj.join("s1.jsonl");
        std::fs::write(&f, line("a", 5) + &line("b", 6)).unwrap();
        let root = d.path().join("projects");
        let mut idx = Index {
            version: INDEX_VERSION,
            ..Default::default()
        };
        idx.refresh(&root).unwrap();
        std::fs::write(&f, line("c", 9)).unwrap();
        idx.refresh(&root).unwrap();
        assert_eq!(idx.files["-p/s1.jsonl"].agg.models["m"].output, 9);
    }
}
