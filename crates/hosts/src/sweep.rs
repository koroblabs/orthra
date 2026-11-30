//! From what a host captured to its spans: the outer capture where captures nest, the earliest
//! pattern's where two capture one range, no string of test code, a doc comment's prose without its
//! tags and examples, and a string of one token as a value. Whichever engine captured them, a
//! tree-sitter query or the lexer, the same captures make the same spans.

use std::cmp::Reverse;

use orthra_text::{TextRange, TextSize};

use crate::{Span, SpanKind};

mod doc;

pub(crate) use doc::DocTags;

/// One capture, of a query or of a lexer, as the sweep reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Captured {
    pub(crate) range: TextRange,
    pub(crate) what: Found,
    /// The pattern that captured it: of two at the same range, the earlier pattern's wins.
    pub(crate) pattern: u32,
    /// A piece of a string between escapes or substitutions, `Hello` of `"Hello\nworld"`, which
    /// is never a string of one token whatever its own text.
    pub(crate) piece: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Found {
    Span(SpanKind),
    /// Claims its range for nothing.
    Skip,
    Test,
}

/// What a host's sweep reads beside its captures.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sweep {
    /// What follows a tag in a doc comment: see [`DocTags`].
    pub(crate) doc_tags: DocTags,
    /// Whether a string of one token is a value rather than text ([`SpanKind::Value`]).
    pub(crate) one_token_strings_are_values: bool,
}

impl Sweep {
    /// The spans the captures make: the outer capture where they nest, the earliest pattern's
    /// where two capture one range, and no string of test code.
    pub(crate) fn sweep(&self, text: &str, mut found: Vec<Captured>, out: &mut Vec<Span>) {
        let tests: Vec<TextRange> = found
            .iter()
            .filter(|capture| capture.what == Found::Test)
            .map(|capture| capture.range)
            .collect();
        found.retain(|capture| capture.what != Found::Test);
        // Outer before inner at the same start, so the sweep keeps the outer capture and drops
        // whatever it holds. At the same range a skip comes first, then a value, which is code, then
        // the rest by pattern: `run: cargo test` is one node captured both as a value and as a
        // string. A match found twice, by an opened node and inside its child, sorts next to
        // itself and is dropped as covered.
        found.sort_by_key(|capture| {
            let rank = match capture.what {
                Found::Skip => 0,
                Found::Span(SpanKind::Value) => 1,
                Found::Span(_) | Found::Test => 2,
            };
            (
                capture.range.start(),
                Reverse(capture.range.end()),
                rank,
                capture.pattern,
            )
        });
        let found = found.into_iter().map(|capture| {
            let kind = match capture.what {
                Found::Span(kind) => Some(kind),
                Found::Skip | Found::Test => None,
            };
            (capture.range, kind, capture.piece)
        });
        let mut covered = TextSize::from(0);
        let mut in_fence = false;
        for (range, kind, piece) in found {
            if range.start() < covered {
                continue;
            }
            covered = range.end();
            match kind {
                None => {}
                Some(SpanKind::String) if tests.iter().any(|test| test.contains_range(range)) => {}
                Some(SpanKind::DocComment) => self.doc_lines(text, range, &mut in_fence, out),
                Some(SpanKind::String)
                    if self.one_token_strings_are_values
                        && !piece
                        && Self::one_token(&text[range]) =>
                {
                    in_fence = false;
                    out.push(Span {
                        range,
                        kind: SpanKind::Value,
                    });
                }
                Some(kind) => {
                    in_fence = false;
                    // A string the grammar split only at an apostrophe, escaped or not, is one
                    // span, so that `didn\'t` is one word: `It didn` and `t work` are not.
                    // tree-sitter-dart ends a piece of a double-quoted string at a bare `'`.
                    if let Some(last) = out.last_mut()
                        && kind == SpanKind::String
                        && last.kind == SpanKind::String
                        && matches!(
                            &text[last.range.end().into()..range.start().into()],
                            "\\'" | "\\’" | "'" | "’"
                        )
                    {
                        last.range = TextRange::new(last.range.start(), range.end());
                        continue;
                    }
                    out.push(Span { range, kind });
                }
            }
        }
    }

    /// Whether the node at `range` of `text` is a piece of a string the query captures between its
    /// escapes and substitutions, and not all of it: an escape or a substitution ends just before
    /// it, `\n` or `${name}`, or starts just after it. A grammar that captures a string whole,
    /// TOML's or YAML's, has a quote or a delimiter there instead.
    pub(crate) fn piece(text: &str, range: std::ops::Range<usize>) -> bool {
        let (before, after) = (&text[..range.start], &text[range.end..]);
        let escape_before = {
            let mut back = before.chars().rev();
            back.next().is_some() && back.next() == Some('\\')
        };
        let substitution_after = after.starts_with(['\\', '{'])
            || after.starts_with("#{")
            || after
                .strip_prefix('$')
                .is_some_and(|rest| rest.starts_with(|c: char| c == '{' || c.is_alphabetic()));
        escape_before || before.ends_with('}') || substitution_after
    }

    /// Whether a string is one token: no space in it, written or escaped. `"Hello\nworld"` is two.
    fn one_token(string: &str) -> bool {
        // A byte at a time: a substring search builds its searcher every call, and three of them
        // a string were most of a keystroke's sweep in helix's `languages.toml` (2026-11-30).
        let bytes = string.as_bytes();
        !string.contains(char::is_whitespace)
            && !bytes
                .windows(2)
                .any(|pair| pair[0] == b'\\' && matches!(pair[1], b'n' | b't' | b'r'))
    }

    /// A declared name's range from its first letter or digit, or `None` if it has none: CSS's
    /// `--brand-color` declares `brand-color`. A name is never a flag, as a chunk that starts with
    /// `-` otherwise reads, and `--recieve-color` went unreported.
    pub(crate) fn name(text: &str, range: std::ops::Range<usize>) -> Option<TextRange> {
        let lead = text.get(range.clone())?.find(char::is_alphanumeric)?;
        Self::trimmed(text, range.start + lead..range.end)
    }

    /// A node's range without the whitespace at its ends, or `None` if nothing is left. A line
    /// comment's node holds its line break, and JSX text the indentation around it.
    pub(crate) fn trimmed(text: &str, range: std::ops::Range<usize>) -> Option<TextRange> {
        let piece = text.get(range.clone())?;
        let start = range.start + (piece.len() - piece.trim_start().len());
        let end = range.end - (piece.len() - piece.trim_end().len());
        if start >= end {
            return None;
        }
        Some(TextRange::new(
            TextSize::try_from(start).ok()?,
            TextSize::try_from(end).ok()?,
        ))
    }
}
