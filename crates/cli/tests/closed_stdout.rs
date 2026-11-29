//! A reader that goes away before the end, as `head` does in `orthra check . | head`: the binary
//! ends quietly with 141, the status a shell gives a program SIGPIPE ended, and says nothing of a
//! panic. A flow test drives no process and cannot see it (lspkit's `docs/working.md`).

use std::{fs, process::Command};

#[test]
fn a_reader_gone_away_ends_the_check_quietly() {
    let dir = std::env::temp_dir().join(format!("orthra-closed-stdout-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("notes.txt");
    fs::write(&file, "teh recieve definately\n").unwrap();
    // The pipe's reading end closed before the process starts: its first line fails to write,
    // whatever the timing.
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let out = Command::new(env!("CARGO_BIN_EXE_orthra"))
        .args(["check", "--isolated"])
        .arg(&file)
        .stdout(writer)
        .output()
        .unwrap();
    fs::remove_dir_all(&dir).unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(141), "stderr: {stderr}");
    assert!(!stderr.contains("panicked"), "stderr: {stderr}");
}
