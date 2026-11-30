//! Comments: where one ends, whether it is a tool's and no prose, and whether it is a doc, by
//! its rule or by what the comments it runs with come right before.

use memchr::memmem;

use orthra_text::TextRange;

use super::{Scanner, to_size};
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
        let Some((rule, open, close)) = self.rules.comments.iter().find_map(|rule| {
            if rule.not.iter().any(|not| rest.starts_with(&**not))
                || !(word_start || !rule.word_start)
            {
                return None;
            }
            let (open, close) = rule.opens(rest)?;
            Some((rule, open, close))
        }) else {
            return false;
        };
        let start = self.at;
        let body = start + open;
        let end = match &close {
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
            // A line comment right below one it goes on with, nothing but its line break and
            // indentation between, is part of it: Haddock's `-- |` and the lines after it, and a
            // run of `--` lines, each one node to tree-sitter's grammar.
            // Only at a line's first column, both of them: indented, each line is a node of its
            // own to tree-sitter-haskell, which is what `joined` and `continues` follow.
            let first_column = start == 0 || self.bytes[start - 1] == b'\n';
            // A doc's line joins a run too, of the kind the run began as: a `-- |` below a line
            // of dashes is the comment's.
            let joins = rule.close.is_none()
                && first_column
                && self
                    .run
                    .is_some_and(|(until, _)| self.right_below(until, start));
            if joins && let Some((until, doc)) = self.run {
                let joined_to = self
                    .out
                    .last_mut()
                    .filter(|last| usize::from(last.range.end()) == self.base + until);
                match joined_to {
                    Some(last) => {
                        last.range = TextRange::new(last.range.start(), to_size(self.base + end));
                    }
                    // A token came between, a name the line before declared: its own.
                    None => self.push(start, end, if doc { Kind::Doc } else { Kind::Comment }),
                }
                self.run = Some((end, doc));
            } else {
                let doc =
                    rule.doc || (!rule.docs.is_empty() && self.documents(&rule.docs, start, end));
                self.run = (rule.close.is_none()
                    && first_column
                    && (doc && rule.continues || rule.joined))
                    .then_some((end, doc));
                let kind = if doc { Kind::Doc } else { Kind::Comment };
                self.push(start, end, kind);
            }
        } else {
            self.run = None;
        }
        self.at = end;
        self.comment_end = end;
        self.declarer.comment();
        true
    }

    /// Whether a comment at `start` is right below what ends at `until`: nothing but one line
    /// break and the line's indentation between.
    pub(super) fn right_below(&self, until: usize, start: usize) -> bool {
        let between = &self.bytes[until.min(start)..start];
        between.iter().all(u8::is_ascii_whitespace)
            && between.iter().filter(|b| **b == b'\n').count() == 1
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
            let Some((open, close)) = self.rules.comments.iter().find_map(|rule| rule.opens(rest))
            else {
                break;
            };
            let body = at + open;
            at = match &close {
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
