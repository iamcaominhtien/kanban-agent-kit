//! The npm launcher runs the real binary with `KANBAN_KIT_NPM=1`. A hook or a skill must name
//! that binary, never the launcher on PATH, and never a copy in the folder `npx` cleans.
mod common;
use common::*;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn copy_bin_to(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let to = dir.join(Path::new(bin()).file_name().unwrap());
    std::fs::copy(bin(), &to).unwrap();
    to
}

fn run_as_npm(sb: &Sb, exe: &Path, args: &[&str]) -> Output {
    // A binary that was copied a moment ago can still be open for writing in a child that a
    // parallel test forked (Linux answers "Text file busy"); that passes in a few milliseconds.
    let mut tries = 0;
    loop {
        let out = Command::new(exe)
            .env_clear()
            .envs(os_env())
            .env("HOME", sb.home())
            .env("PATH", sb.dir.path().join("empty"))
            .env("KANBAN_KIT_NPM", "1")
            .current_dir(sb.proj())
            .args(args)
            .output();
        match out {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 50 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            other => return other.unwrap(),
        }
    }
}

#[test]
fn a_hook_is_refused_for_a_binary_in_the_npx_cache_and_says_to_install_globally() {
    let sb = Sb::new();
    let exe = copy_bin_to(
        &sb.dir
            .path()
            .join("cache/_npx/abc123/node_modules/kanban-kit/bin"),
    );
    let o = run_as_npm(
        &sb,
        &exe,
        &["install", "limit-agents", "--scope", "user", "--dry-run"],
    );
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    assert!(se(&o).contains("npm i -g kanban-kit"), "{}", se(&o));
}

#[test]
fn a_hook_names_the_binary_the_launcher_runs_not_the_launcher_on_path() {
    let sb = Sb::new();
    let exe = copy_bin_to(
        &sb.dir
            .path()
            .join("global/node_modules/kanban-kit-test/bin"),
    );
    let o = run_as_npm(
        &sb,
        &exe,
        &["install", "limit-agents", "--scope", "user", "--dry-run"],
    );
    assert!(o.status.success(), "{}", se(&o));
    assert!(so(&o).contains("kanban-kit-test"), "{}", so(&o));
}

#[test]
fn a_skill_is_refused_for_a_binary_in_the_npx_cache_too() {
    let sb = Sb::new();
    let exe = copy_bin_to(
        &sb.dir
            .path()
            .join("cache/_npx/abc123/node_modules/kanban-kit/bin"),
    );
    let o = run_as_npm(
        &sb,
        &exe,
        &["install", "kanban-ticket", "--scope", "user", "--dry-run"],
    );
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    assert!(se(&o).contains("npm i -g kanban-kit"), "{}", se(&o));
}
