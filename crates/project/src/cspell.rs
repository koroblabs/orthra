//! A way in from cspell and VS Code's Code Spell Checker: the words a project taught it, read as
//! the project's words, so a project moving to orthra keeps them (`docs/03-roadmap.md`, Phase 3).
//!
//! Read at a project's root: cspell's JSON configuration, under any of the names it looks for, with
//! its `words`, its `ignoreWords` and the local word lists `dictionaryDefinitions` names and
//! `dictionaries` turns on; and VS Code's `.vscode/settings.json`, with `cSpell.words` and
//! `cSpell.ignoreWords`. Both are JSON with comments and trailing commas. cspell's YAML and
//! JavaScript configurations are not read.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;

#[cfg(test)]
mod tests;

/// cspell's JSON configuration, by the names it looks for at a project's root.
const FILES: &[&str] = &[
    "cspell.json",
    ".cspell.json",
    "cSpell.json",
    ".cSpell.json",
    "cspell.config.json",
    ".cspell.config.json",
];

/// VS Code's settings for the workspace, where Code Spell Checker keeps a project's words.
const VSCODE: &str = ".vscode/settings.json";

/// What a project taught cspell: its words, and what was said about a file that would not read.
#[derive(Debug, Default)]
pub(crate) struct Taught {
    pub(crate) words: Vec<String>,
    pub(crate) problems: Vec<String>,
}

impl Taught {
    /// What the project at `root` taught cspell.
    pub(crate) fn read(root: &Path) -> Taught {
        let mut taught = Taught::default();
        // The names as the root lists them, so that a file is read under its own name only: on a
        // file system that ignores case, as macOS's does, `cSpell.json` opens `cspell.json`, and
        // asking for both read the one file twice.
        let listed: Vec<String> = fs::read_dir(root)
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .collect();
        for name in FILES
            .iter()
            .filter(|name| listed.iter().any(|it| it == *name))
        {
            let file = root.join(name);
            let Some(json) = taught.json(&file) else {
                continue;
            };
            taught.list(&json, "words");
            taught.list(&json, "ignoreWords");
            let enabled: Vec<&str> = json
                .get("dictionaries")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            for definition in json
                .get("dictionaryDefinitions")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let (Some(name), Some(path)) = (
                    definition.get("name").and_then(Value::as_str),
                    definition.get("path").and_then(Value::as_str),
                ) else {
                    continue;
                };
                if enabled.contains(&name) {
                    taught.word_list(root, &file, path);
                }
            }
        }
        if let Some(json) = taught.json(&root.join(VSCODE)) {
            taught.list(&json, "cSpell.words");
            taught.list(&json, "cSpell.ignoreWords");
        }
        taught
    }

    /// The files whose change changes what the project taught: a server watches them.
    pub(crate) fn files(root: &Path) -> Vec<PathBuf> {
        FILES
            .iter()
            .chain([&VSCODE])
            .map(|name| root.join(name))
            .collect()
    }

    /// `file` read as JSON with comments, `None` when there is no such file. One that does not
    /// read is a problem said out loud, as a broken `orthra.toml` is.
    fn json(&mut self, file: &Path) -> Option<Value> {
        let text = fs::read_to_string(file).ok()?;
        match serde_json::from_str(&plain_json(&text)) {
            Ok(json) => Some(json),
            Err(err) => {
                self.problems.push(format!("{}: {err}", file.display()));
                None
            }
        }
    }

    /// The strings of the list under `key` in `json`.
    fn list(&mut self, json: &Value, key: &str) {
        let words = json
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|word| !word.is_empty())
            .map(str::to_owned);
        self.words.extend(words);
    }

    /// A word list a configuration at `config` names by `path`, relative to it: one word a line,
    /// with cspell's markers left off. Never a file outside the project: a repository's settings
    /// read nothing of the machine's.
    fn word_list(&mut self, root: &Path, config: &Path, path: &str) {
        let Some(dir) = config.parent() else {
            return;
        };
        let (Ok(list), Ok(root)) = (dir.join(path).canonicalize(), root.canonicalize()) else {
            return;
        };
        if !list.starts_with(&root) {
            return;
        }
        let Ok(text) = fs::read_to_string(&list) else {
            return;
        };
        let words = text
            .lines()
            .map(str::trim)
            // `#` starts a comment and `!` a word cspell forbids; `~`, `+` and `*` mark how a word
            // may be written, and are not part of it.
            .filter(|line| !line.is_empty() && !line.starts_with(['#', '!']))
            .map(|line| line.trim_matches(['~', '+', '*']))
            .filter(|word| !word.is_empty())
            .map(str::to_owned);
        self.words.extend(words);
    }
}

/// `text`, JSON with comments and trailing commas, as plain JSON: `//` and `/* */` comments outside
/// strings left out, and a comma before a closing bracket or brace dropped. VS Code's settings and
/// cspell's configuration are written this way.
fn plain_json(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            match c {
                '\\' => out.extend(chars.next()),
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match (c, chars.peek()) {
            ('"', _) => {
                in_string = true;
                out.push(c);
            }
            ('/', Some('/')) => {
                for skipped in chars.by_ref() {
                    if skipped == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut last = '\0';
                for skipped in chars.by_ref() {
                    if last == '*' && skipped == '/' {
                        break;
                    }
                    last = skipped;
                }
            }
            (']' | '}', _) => {
                let kept = out.trim_end().len();
                if out[..kept].ends_with(',') {
                    out.truncate(kept - 1);
                }
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}
