//! What the binary makes of its arguments. A check of nothing finds nothing, so an argument
//! misread as a path is a CI job that passes for good: the exit status is what these hold.

use std::process::Command;

use expect_test::{Expect, expect};

/// Runs `orthra` with `args` and compares its exit status, stdout and stderr, whole.
fn check(args: &[&str], expected: Expect) {
    let out = Command::new(env!("CARGO_BIN_EXE_orthra"))
        .args(args)
        .output()
        .unwrap();
    expected.assert_eq(&format!(
        "exit {}\n[stdout]\n{}[stderr]\n{}",
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    ));
}

#[test]
fn a_path_that_is_not_there_fails_the_check() {
    check(
        &[
            "check",
            "--isolated",
            "src/main.rs",
            "no/such/dir",
            "nor-this.md",
        ],
        expect![[r#"
            exit 2
            [stdout]
            [stderr]
            orthra: no/such/dir: no such file or directory
            orthra: nor-this.md: no such file or directory
        "#]],
    );
}

#[test]
fn a_path_that_is_not_there_fails_the_ratchet() {
    check(
        &["check", "--isolated", "--ratchet", "no/such/dir"],
        expect![[r#"
        exit 2
        [stdout]
        [stderr]
        orthra: no/such/dir: no such file or directory
    "#]],
    );
}

#[test]
fn a_path_that_is_not_there_fails_the_budgets() {
    check(
        &["perf", "no/such/dir"],
        expect![[r#"
        exit 2
        [stdout]
        [stderr]
        orthra: no/such/dir: no such file or directory
    "#]],
    );
}

#[test]
fn an_unknown_option_is_not_a_path() {
    check(
        &["check", "--rachet", "src/main.rs"],
        expect![[r#"
        exit 2
        [stdout]
        [stderr]
        orthra check: unknown option --rachet
        usage: orthra check [--lang <tag>]... [--suggest <n> [--context]] [--ratchet] [--baseline <file>] [--update-baseline] [--files] <path>...
    "#]],
    );
}

#[test]
fn help_is_answered_whatever_the_command() {
    check(
        &["check", "--help"],
        expect![[r#"
        exit 0
        [stdout]
        usage: orthra check [--lang <tag>]... [--suggest <n> [--context]] [--ratchet] [--baseline <file>] [--update-baseline] [--files] <path>...
               orthra explain [--lang <tag>]... <file>:<line>:<column>
               orthra pack list | install <tag> [--from <file>]...
               orthra model list | install <name> [--from <file>]...
               orthra perf <path>...
               orthra serve
        [stderr]
    "#]],
    );
    check(
        &["serve", "-h"],
        expect![[r#"
        exit 0
        [stdout]
        usage: orthra check [--lang <tag>]... [--suggest <n> [--context]] [--ratchet] [--baseline <file>] [--update-baseline] [--files] <path>...
               orthra explain [--lang <tag>]... <file>:<line>:<column>
               orthra pack list | install <tag> [--from <file>]...
               orthra model list | install <name> [--from <file>]...
               orthra perf <path>...
               orthra serve
        [stderr]
    "#]],
    );
}
