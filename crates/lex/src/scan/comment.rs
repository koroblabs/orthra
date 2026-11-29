//! Comments: where one ends, whether it is a tool's and no prose, and whether it is a doc, by
//! its rule or by what the comments it runs with come right before.

use memchr::memmem;

use super::Scanner;
use crate::Kind;

impl Scanner<'_, '_> {
    pub(super) fn comment(&mut self) -> bool {
        let rest = &self.text[self.at..];
        // A shell's `#` opens a comment only where a word begins: `${name#prefix}` and `$#` are
        // the parameters'.
        let word_start = self.at == 0
            || matches!(
                self.bytes[self.at - 1],
                b' ' | b'\t' | b'\n' | b'\r' | b';' | b'(' | b')' | b'|' | b'&' | b'`'
            );
        let Some(rule) = self.rules.comments.iter().find(|rule| {
            rest.starts_with(&*rule.open)
                && !rule.not.iter().any(|not| rest.starts_with(&**not))
                && (word_start || !rule.word_start)
        }) else {
            return false;
        };
        let start = self.at;
        let body = start + rule.open.len();
        let end = match &rule.close {
            None => {
                let line = memchr::memchr(b'\n', &self.bytes[body..])
                    .map_or(self.bytes.len(), |i| body + i);
                rule.ends
                    .iter()
                    .filter_map(|end| self.text[body..line].find(&**end).map(|i| body + i))
                    .min()
                    .unwrap_or(line)
            }
            Some(close) => {
                let mut depth = 1usize;
                let mut at = body;
                loop {
                    let rest = &self.bytes[at..];
                    let next_close = memmem::find(rest, close.as_bytes());
                    let next_open = if rule.nested {
                        memmem::find(rest, rule.open.as_bytes())
                    } else {
                        None
                    };
                    match (next_open, next_close) {
                        (Some(open), Some(shut)) if open < shut => {
                            depth += 1;
                            at += open + rule.open.len();
                        }
                        (_, Some(shut)) => {
                            depth -= 1;
                            at += shut + close.len();
                            if depth == 0 {
                                break at;
                            }
                        }
                        (_, None) => break self.bytes.len(),
                    }
                }
            }
        };
        // A tool's comment, `// NOLINT(...)`, is no prose.
        let text = self.text[body..end].trim_start();
        if !self
            .rules
            .directives
            .iter()
            .any(|directive| text.starts_with(&**directive))
        {
            let doc = rule.doc || (!rule.docs.is_empty() && self.documents(&rule.docs, start, end));
            let kind = if doc { Kind::Doc } else { Kind::Comment };
            self.push(start, end, kind);
        }
        self.at = end;
        self.comment_end = end;
        self.declarer.comment();
        true
    }

    /// Whether the comments the one from `start` to `end` runs with, nothing but space between
    /// them, come right before one of `docs`: Go's doc comment, before `func`.
    fn documents(&mut self, docs: &[Box<str>], start: usize, end: usize) -> bool {
        if let Some((from, to, doc)) = self.doc_run
            && from <= start
            && end <= to
        {
            return doc;
        }
        let mut at = end;
        loop {
            while self.bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
                at += 1;
            }
            let rest = &self.text[at..];
            let Some(rule) = self
                .rules
                .comments
                .iter()
                .find(|rule| rest.starts_with(&*rule.open))
            else {
                break;
            };
            let body = at + rule.open.len();
            at = match &rule.close {
                None => memchr::memchr(b'\n', &self.bytes[body..])
                    .map_or(self.bytes.len(), |i| body + i),
                Some(close) => memmem::find(&self.bytes[body..], close.as_bytes())
                    .map_or(self.bytes.len(), |i| body + i + close.len()),
            };
        }
        let word_end = self.word_end(at);
        let doc = docs.iter().any(|doc| **doc == self.text[at..word_end]);
        // What follows the run decides it: an edit there makes a doc of each comment of it.
        self.reach.set(self.reach.get().max(word_end + 1));
        self.doc_run = Some((start, at, doc));
        doc
    }
}
