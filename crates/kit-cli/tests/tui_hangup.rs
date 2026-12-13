//! A TUI whose terminal disappears must exit, not spin at 100% CPU forever.
#![cfg(unix)]
mod common;
use common::*;
use std::os::fd::FromRawFd;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn the_tui_exits_when_its_terminal_is_closed() {
    let sb = Sb::new();
    let (mut master, mut slave) = (0, 0);
    let ok = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    assert_eq!(ok, 0);
    unsafe {
        // the child must not inherit the master, or closing it never hangs the terminal up
        libc::fcntl(master, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(slave, libc::F_SETFD, libc::FD_CLOEXEC);
    }
    let mk = || unsafe { Stdio::from(std::fs::File::from_raw_fd(libc::dup(slave))) };
    let mut child = unsafe {
        use std::os::unix::process::CommandExt;
        Command::new(bin())
            .env_clear()
            .env("HOME", sb.home())
            .env("PATH", std::env::var("PATH").unwrap())
            .env("TERM", "xterm")
            .current_dir(sb.proj())
            .args(["tui", "--scope", "user"])
            .stdin(mk())
            .stdout(mk())
            .stderr(mk())
            .pre_exec(|| {
                libc::setsid();
                libc::ioctl(0, libc::TIOCSCTTY as _, 0); // the terminal is its controlling one
                Ok(())
            })
            .spawn()
            .unwrap()
    };
    std::thread::sleep(Duration::from_millis(1200));
    unsafe {
        libc::close(master);
        libc::close(slave);
    }
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break Some(s);
        }
        if start.elapsed() > Duration::from_secs(8) {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(
        status.is_some(),
        "the TUI kept running after its terminal was closed"
    );
}
