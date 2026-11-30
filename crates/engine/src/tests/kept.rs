//! A check of an open document, through what its last check kept, finds what a check of its text
//! alone finds, after every edit of seeded random sweeps: its words copied in runs, the lines that
//! name people carried over, its verdicts reused. Made of what moves a word to another line, or
//! makes a line name people: a label, a copyright sign, an email, a handle, a span's markers.

use lspkit_fuzz::Edits;

use crate::{Engine, Parsed};

const PALETTE: &[&str] = &[
    "\n",
    "\n\n",
    "Author: ",
    "Copyright ",
    "(c) ",
    "© ",
    "<jane@example.com>",
    "TODO(nweiz)",
    "**",
    "`",
    "*",
    "# ",
    "- ",
    "[x]",
    " ",
    "Recieve ",
    "teh ",
    "Jane Doe ",
    ": ",
    "a",
];

const PAGE: &str = r#"# Notes that somebody wrote

Author: Jane Doe
Copyright (c) 2024 Olivier Poitrey and **Ricardo Quesada**

A paragraph that recieves teh words of a writer, over
two lines, with `code` and *emphasis*.

- Jane Doe <jane@example.com>
- an item that says nothing about anybody

The last paragraph, written by Created by Olivier Poitrey on a day.
"#;

const SOURCE: &str = r#"// Author: Jane Doe <jane@example.com>
// Copyright © 2024 Olivier Poitrey
fn main() {
    // TODO(nweiz): recieve the words, and teh rest.
    let greeting = "Hello, wrold";
}
"#;

/// Keys the document declares, and words elsewhere in it that only its declaring makes words:
/// an edit to a key changes what the document declares, and the verdicts that asked about it.
const SETTINGS: &str = r#"# Settings that name qzxvframe, and the qzxvpane it holds.
[qzxvframe]
qzxvpane = "the qzxvframe it is in"
title = "a qzxvpane of words"

[other]
name = "nothing declared here"
"#;

/// What moves a key: a letter typed into one, a new one, and a value naming one.
const KEYS: &[&str] = &[
    "q",
    "z",
    "x",
    "\n",
    "qzxvpane",
    "qzxvframe",
    " = ",
    "[",
    "]",
    "\"",
    "#",
];

/// Seeded edits to `text` read as `language`, checked after every `every` of them both ways.
fn sweep(engine: &mut Engine, language: &str, text: &str, seed: u64, every: usize) {
    sweep_with(engine, language, text, PALETTE, seed, every);
}

/// [`sweep`], with edits made of `palette`.
fn sweep_with(
    engine: &mut Engine,
    language: &str,
    text: &str,
    palette: &[&str],
    seed: u64,
    every: usize,
) {
    let mut text = text.to_owned();
    let mut parsed = Parsed::default();
    engine.check_reusing(language, &text, &mut parsed);
    let mut edits = Edits::new(seed, palette).span(3);
    let mut made = Vec::new();
    for round in 0..200 {
        let edit = edits.next(&text);
        parsed.edit(&text, edit.range, &edit.insert);
        edit.apply(&mut text);
        made.push(edit.to_string());
        if round % every != 0 {
            continue;
        }
        let kept = engine.check_reusing(language, &text, &mut parsed);
        assert_eq!(
            kept,
            engine.check(language, &text),
            "seed {seed}, after the edits {made:?}, the text:\n{text}"
        );
    }
}

#[test]
fn a_kept_check_of_markdown_is_a_fresh_one_after_every_edit() {
    let mut engine = Engine::new(&["en-US"]).unwrap();
    for seed in 1..=12 {
        sweep(&mut engine, "markdown", PAGE, seed, 1);
        sweep(&mut engine, "markdown", PAGE, seed + 100, 3);
    }
}

#[test]
fn a_kept_check_of_code_is_a_fresh_one_after_every_edit() {
    let mut engine = Engine::new(&["en-US"]).unwrap();
    for seed in 1..=12 {
        sweep(&mut engine, "rust", SOURCE, seed, 1);
        sweep(&mut engine, "rust", SOURCE, seed + 100, 3);
    }
}

#[test]
fn a_kept_check_whose_declarations_change_is_a_fresh_one_after_every_edit() {
    let mut engine = Engine::new(&["en-US"]).unwrap();
    for seed in 1..=12 {
        sweep_with(&mut engine, "toml", SETTINGS, KEYS, seed, 1);
        sweep_with(&mut engine, "toml", SETTINGS, KEYS, seed + 100, 3);
    }
}
