//! One test per hand-made shape fixture (`tests/fixtures/shapes`, see the README there).

use kit_usage::index::{Index, INDEX_VERSION};
use kit_usage::report;
use std::path::{Path, PathBuf};

fn shapes() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shapes/.claude/projects")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (p, q) = (e.path(), to.join(e.file_name()));
        if p.is_dir() {
            copy_dir(&p, &q);
        } else {
            std::fs::copy(&p, &q).unwrap();
        }
    }
}

fn sandbox() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("projects");
    copy_dir(&shapes(), &root);
    (d, root)
}

fn index(root: &Path) -> Index {
    let mut idx = Index {
        version: INDEX_VERSION,
        ..Default::default()
    };
    idx.refresh(root).unwrap();
    idx
}

const NOW: &str = "2027-01-01T00:00:00Z";

fn row(rows: &[report::SessionRow], id: &str) -> report::SessionRow {
    rows.iter()
        .find(|r| r.session_id == id)
        .unwrap_or_else(|| panic!("no session {id}"))
        .clone()
}

#[test]
fn every_shape_fixture_is_there() {
    for dir in [
        "-shape-trunc",
        "-shape-worktree",
        "-shape-badline",
        "-shape-hook",
        "-shape-deleted",
        "-shape-empty",
        "-shape-unicode",
        "-shape-orphan",
    ] {
        assert!(shapes().join(dir).is_dir(), "{dir}");
    }
}

#[test]
fn f_trunc_waits_for_its_last_line() {
    let (_d, root) = sandbox();
    let mut idx = index(&root);
    let r = row(&report::sessions(&idx, NOW, 120), "trunc");
    assert_eq!(r.tokens.input, 300); // the half line (input 300) is not counted yet
                                     // the writer finishes the line: only now it counts
    let p = root.join("-shape-trunc/trunc.jsonl");
    let mut text = std::fs::read_to_string(&p).unwrap();
    let full = r#"{"type":"assistant","sessionId":"trunc","cwd":"/shape/p","timestamp":"2026-10-01T10:02:00Z","version":"2.1.0","message":{"id":"m3","model":"claude-sonnet-4-6","content":[],"usage":{"input_tokens":300,"output_tokens":5,"cache_read_input_tokens":0,"cache_creation_input_tokens":0}}}"#;
    let cut = text.rfind('\n').unwrap() + 1;
    text.truncate(cut);
    text.push_str(full);
    text.push('\n');
    std::fs::write(&p, text).unwrap();
    idx.refresh(&root).unwrap();
    assert_eq!(
        row(&report::sessions(&idx, NOW, 120), "trunc").tokens.input,
        600
    );
}

#[test]
fn f_worktree_folds_the_worktrees_into_their_repository() {
    let (_d, root) = sandbox();
    let t = report::totals(&index(&root), true);
    assert_eq!(
        t.by_project["/shape/repo"].input,
        100 + 200 + 400,
        "{:?}",
        t.by_project.keys()
    );
}

#[test]
fn f_badline_skips_what_is_not_a_record_and_counts_it() {
    let (_d, root) = sandbox();
    let r = row(&report::sessions(&index(&root), NOW, 120), "bad");
    assert_eq!(r.tokens.input, 300, "BOM and CRLF do not hide a record");
    assert_eq!(
        r.skipped_lines, 2,
        "the text line and the NUL line; blank lines are not counted"
    );
}

#[test]
fn f_hook_counts_the_failed_hook() {
    let (_d, root) = sandbox();
    let i = kit_usage::insights::compute(&index(&root), true);
    assert_eq!((i.hooks_ok, i.hooks_failed), (1, 1));
}

#[test]
fn f_deleted_keeps_its_row_marked_deleted() {
    let (_d, root) = sandbox();
    let mut idx = index(&root);
    assert!(!row(&report::sessions(&idx, NOW, 120), "gone").deleted);
    std::fs::remove_file(root.join("-shape-deleted/gone.jsonl")).unwrap();
    idx.refresh(&root).unwrap();
    let r = row(&report::sessions(&idx, NOW, 120), "gone");
    assert!(r.deleted);
    assert_eq!(r.tokens.input, 100);
}

#[test]
fn f_empty_has_no_session_but_a_metadata_only_file_is_listed_without_numbers() {
    let (_d, root) = sandbox();
    let rows = report::sessions(&index(&root), NOW, 120);
    assert!(
        rows.iter().all(|r| r.session_id != "empty"),
        "a zero-byte file is not a session"
    );
    let m = row(&rows, "meta");
    assert!(m.models.is_empty());
    assert_eq!(m.cost.usd, None);
    assert_eq!(m.cost.source, "no-usage");
}

#[test]
fn f_unicode_names_are_kept_and_cut_at_64() {
    let (_d, root) = sandbox();
    let idx = index(&root);
    let r = row(&report::sessions(&idx, NOW, 120), "uni");
    assert_eq!(r.cwd.as_deref(), Some("/shape/ünï/日本語 dir"));
    let e = idx
        .files
        .values()
        .find(|e| e.agg.session_id == "uni")
        .unwrap();
    let tool = e.agg.tools.keys().next().unwrap();
    assert_eq!(tool.chars().count(), 64);
    assert!(tool.starts_with("mcp__日本語__"));
}

#[test]
fn f_orphan_sub_is_a_session_row_marked_as_a_deleted_transcript() {
    let (_d, root) = sandbox();
    let idx = index(&root);
    let rows = report::sessions(&idx, NOW, 120);
    let o = row(&rows, "gone-parent");
    assert!(o.orphan && o.deleted);
    assert_eq!(o.tokens.input, 100);
    assert_eq!(o.agents, 1);
    assert!(o.cost.note.unwrap().contains("main transcript was deleted"));
    assert_eq!(report::orphan_subagents(&idx), 1);
}
