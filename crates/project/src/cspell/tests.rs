use std::{
    fs,
    sync::atomic::{AtomicUsize, Ordering},
};

use expect_test::{Expect, expect};

use super::Taught;

/// What a project of `files` taught cspell, rendered: its words, then its problems.
fn check(files: &[(&str, &str)], expect: Expect) {
    // A directory of its own for each call: the tests run on threads of one process.
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "orthra-cspell-{}-{}",
        std::process::id(),
        CALLS.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let taught = Taught::read(&root);
    let problems: Vec<String> = taught
        .problems
        .iter()
        .map(|problem| problem.replace(&*root.to_string_lossy(), "<root>"))
        .collect();
    let _ = fs::remove_dir_all(&root);
    expect.assert_eq(&format!(
        "words {:?}\nproblems {:?}\n",
        taught.words, problems
    ));
}

/// cspell's words and ignored words, its word list turned on, and VS Code's, in JSON with comments
/// and trailing commas; a list it defines and does not turn on is not read.
#[test]
fn a_project_keeps_what_it_taught_cspell() {
    check(
        &[
            (
                ".cspell.json",
                r#"{
  // The project's names.
  "words": ["qzxvalpha", "Qzxvbeta",],
  "ignoreWords": ["qzxvgamma"], /* not a typo */
  "dictionaryDefinitions": [
    { "name": "project-words", "path": "./project-words.txt" },
    { "name": "unused", "path": "./unused.txt" },
  ],
  "dictionaries": ["project-words", "en_US"],
}"#,
            ),
            (
                "project-words.txt",
                "# words\nqzxvdelta\n~qzxvepsilon\n!qzxvforbidden\n\n",
            ),
            ("unused.txt", "qzxvunused\n"),
            (
                ".vscode/settings.json",
                "{\n  \"editor.tabSize\": 4,\n  // Code Spell Checker\n  \"cSpell.words\": [\"qzxvzeta\"],\n}\n",
            ),
        ],
        expect![[r#"
            words ["qzxvalpha", "Qzxvbeta", "qzxvgamma", "qzxvdelta", "qzxvepsilon", "qzxvzeta"]
            problems []
        "#]],
    );
}

/// A configuration that does not read is said out loud, and a word list outside the project is not
/// read.
#[test]
fn a_broken_configuration_is_said_and_nothing_outside_is_read() {
    check(
        &[
            ("cspell.json", "{ \"words\": [\"qzxvalpha\" }"),
            (
                ".cspell.json",
                r#"{ "dictionaryDefinitions": [{ "name": "out", "path": "../../etc/hostname" }], "dictionaries": ["out"] }"#,
            ),
        ],
        expect![[r#"
            words []
            problems ["<root>/cspell.json: expected `,` or `]` at line 1 column 25"]
        "#]],
    );
}
