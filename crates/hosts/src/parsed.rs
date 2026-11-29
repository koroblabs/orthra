//! What a host keeps of a document between two checks of it, so that a keystroke is parsed again
//! where it changed and not from the start.
//!
//! A tree-sitter host keeps its tree. Every edit to the text is told to the tree, in order, before
//! the next check parses with it: tree-sitter then reuses whatever the edits did not touch. A tree
//! is handed back only to the host that made it. One whose edits do not add up to the text it is
//! checked with means an edit was not told: a bug, which fails every test build, and which a
//! release build pays for with one full parse rather than a wrong span.
//!
//! A lexical host keeps the lexer's scan (`orthra_lex::Lexed`), told of the same edits, which it
//! reads again only around them. A host that parses whole every time keeps nothing here.

use std::fmt;

use orthra_text::{TextRange, TextSize};
use tree_sitter::{InputEdit, Point, Tree};

use crate::sweep::Captured;

#[cfg(test)]
mod tests;

#[derive(Default)]
pub struct Parsed {
    pub(crate) kept: Option<Kept>,
    /// The lexer's last scan of the document, and the host that made it.
    pub(crate) lexed: Option<(&'static str, orthra_lex::Lexed<'static>)>,
    /// The Markdown host's last parse: see `markdown.rs`.
    pub(crate) markdown: Option<crate::markdown::Kept>,
}

pub(crate) struct Kept {
    /// The host that made the tree.
    pub(crate) host: &'static str,
    pub(crate) tree: Tree,
    /// The length of the text the tree describes, once the edits told since are applied.
    pub(crate) len: usize,
    /// What the query captured in each of the tree's nodes it was run over whole: see
    /// `tree_sitter_host`'s `Loaded::capture_reusing`.
    pub(crate) captured: KeptCaptures,
    /// How many nodes the last check queried again rather than reusing, for the tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) queried_again: usize,
}

/// What the query captured in each node of a kept tree it was run over whole, by the node's range
/// and kind, told of every edit as the tree is: a node an edit touches, at its edges too, is
/// dropped, and the ones after it move. A node is not known by its id: tree-sitter makes new nodes
/// of text an edit did not reach, and on a keystroke in the middle of phrost's `skeleton.rs` 48 of
/// the 69 items before it had new ids (2026-11-29).
#[derive(Default)]
pub(crate) struct KeptCaptures {
    /// In order of range: the nodes queried whole do not overlap.
    nodes: Vec<KeptNode>,
}

struct KeptNode {
    range: TextRange,
    kind: u16,
    /// Relative to the node's start.
    captured: Box<[Captured]>,
}

impl KeptCaptures {
    /// Captures for nodes given in any order.
    pub(crate) fn new(mut nodes: Vec<(TextRange, u16, Box<[Captured]>)>) -> KeptCaptures {
        nodes.sort_unstable_by_key(|(range, kind, _)| (range.start(), range.end(), *kind));
        KeptCaptures {
            nodes: nodes
                .into_iter()
                .map(|(range, kind, captured)| KeptNode {
                    range,
                    kind,
                    captured,
                })
                .collect(),
        }
    }

    /// What was captured in the node of `kind` at `range`, taken out: each node of a tree is
    /// asked for once.
    pub(crate) fn take(&mut self, range: TextRange, kind: u16) -> Option<Box<[Captured]>> {
        let key = (range.start(), range.end(), kind);
        let at = self
            .nodes
            .partition_point(|node| (node.range.start(), node.range.end(), node.kind) < key);
        self.nodes
            .get_mut(at)
            .filter(|node| node.range == range && node.kind == kind)
            .map(|node| std::mem::take(&mut node.captured))
    }

    fn edit(&mut self, range: TextRange, inserted: TextSize) {
        let (start, end) = (range.start(), range.end());
        self.nodes.retain_mut(|node| {
            if node.range.end() < start {
                true
            } else if node.range.start() > end {
                // After the edit: `node.range.start() > end >= end - start`, so this cannot wrap.
                node.range = TextRange::at(
                    node.range.start() - (end - start) + inserted,
                    node.range.len(),
                );
                true
            } else {
                false
            }
        });
    }
}

impl Parsed {
    /// `range` of `before`, the text as it is now, is about to become `inserted`.
    pub fn edit(&mut self, before: &str, range: TextRange, inserted: &str) {
        if let Some((_, lexed)) = &mut self.lexed {
            lexed.edit(range, inserted.len());
        }
        if let Some(markdown) = &mut self.markdown {
            markdown.edit(range, inserted.len());
        }
        let Some(kept) = &mut self.kept else {
            return;
        };
        let (start, old_end) = (usize::from(range.start()), usize::from(range.end()));
        let Some(replaced) = before.get(start..old_end) else {
            self.kept = None;
            return;
        };
        let start_position = point_at(before, start);
        kept.tree.edit(&InputEdit {
            start_byte: start,
            old_end_byte: old_end,
            new_end_byte: start + inserted.len(),
            start_position,
            old_end_position: advance(start_position, replaced),
            new_end_position: advance(start_position, inserted),
        });
        kept.len = kept.len - replaced.len() + inserted.len();
        kept.captured.edit(range, TextSize::of(inserted));
    }

    /// The text is about to be replaced whole: nothing of the old tree is worth keeping.
    pub fn clear(&mut self) {
        self.kept = None;
        self.lexed = None;
        self.markdown = None;
    }

    /// What `host` kept, if its tree describes a text of `len` bytes.
    pub(crate) fn take(&mut self, host: &'static str, len: usize) -> Option<Kept> {
        let kept = self.kept.take().filter(|kept| kept.host == host)?;
        debug_assert_eq!(
            kept.len, len,
            "the text changed by an edit its tree was not told of"
        );
        (kept.len == len).then_some(kept)
    }
}

impl fmt::Debug for Parsed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Parsed")
            .field("host", &self.kept.as_ref().map(|kept| kept.host))
            .finish_non_exhaustive()
    }
}

/// The row and byte column of `at` in `text`, as tree-sitter counts them: rows end at `\n`.
fn point_at(text: &str, at: usize) -> Point {
    let before = &text.as_bytes()[..at];
    let row = before.iter().filter(|&&byte| byte == b'\n').count();
    let column = at
        - before
            .iter()
            .rposition(|&byte| byte == b'\n')
            .map_or(0, |i| i + 1);
    Point { row, column }
}

/// Where `from` ends up after `text` is written at it.
fn advance(from: Point, text: &str) -> Point {
    match text.as_bytes().iter().rposition(|&byte| byte == b'\n') {
        None => Point {
            row: from.row,
            column: from.column + text.len(),
        },
        Some(last) => Point {
            row: from.row + text.bytes().filter(|&byte| byte == b'\n').count(),
            column: text.len() - last - 1,
        },
    }
}
