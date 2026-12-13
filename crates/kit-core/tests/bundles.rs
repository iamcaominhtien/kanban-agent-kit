//! Every bundle in the repository's `bundles/` folder is built into the binary, unchanged.
use kit_core::bundles::{from_embedded, EMBEDDED};
use std::fs;
use std::path::{Path, PathBuf};

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    if !dir.is_dir() {
        return; // a bundle with hooks only has no files folder
    }
    for e in fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            files_under(&p, out);
        } else {
            out.push(p);
        }
    }
}

#[test]
fn every_file_under_bundles_is_embedded_and_identical() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bundles");
    let mut seen = 0;
    for dir in fs::read_dir(&root).unwrap().flatten().map(|e| e.path()) {
        if !dir.join("bundle.json").is_file() {
            continue;
        }
        seen += 1;
        let json = fs::read_to_string(dir.join("bundle.json")).unwrap();
        let emb = EMBEDDED.iter().find(|e| e.json == json).unwrap_or_else(|| {
            panic!("{} is not in bundles::EMBEDDED (or differs)", dir.display())
        });
        let mut files = Vec::new();
        files_under(&dir.join("files"), &mut files);
        let on_disk: Vec<String> = files
            .iter()
            .map(|f| {
                f.strip_prefix(dir.join("files"))
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        for k in &on_disk {
            assert!(
                emb.files.iter().any(|(e, _)| e == k),
                "{k} is under {} but not built into the binary: add it to bundles::EMBEDDED",
                dir.display()
            );
        }
        for (e, _) in emb.files {
            assert!(
                on_disk.iter().any(|k| k == e),
                "{e} is built in but missing on disk"
            );
        }
        for f in files {
            let key = f
                .strip_prefix(dir.join("files"))
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let want = fs::read_to_string(&f).unwrap();
            let got = emb
                .files
                .iter()
                .find(|(k, _)| *k == key)
                .unwrap_or_else(|| panic!("{key} is not embedded"));
            assert_eq!(got.1, want, "{key} differs from the file on disk");
        }
    }
    assert_eq!(
        seen,
        EMBEDDED.len(),
        "an embedded bundle has no folder under bundles/"
    );
}

#[test]
fn embedded_bundles_parse_and_validate() {
    for e in EMBEDDED {
        let b = from_embedded(e).expect("a built-in bundle must be valid");
        assert!(!b.files.is_empty() || !b.hooks.is_empty(), "{}", b.name);
    }
}
