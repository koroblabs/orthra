//! A host read by the lexer (`orthra-lex`) from its language's `lex.toml`, in place of tree-sitter
//! and its `spell.scm`. Everything else about the language, its ids, extensions, conventions,
//! vocabulary and doc tags, is its tree-sitter host's while both engines exist, so the two read a
//! file differently only where they find its prose differently. Its captures go through the same
//! sweep as a query's (`sweep.rs`).
//!
//! The lexer reads a document whole on every check, keystrokes included: one pass over the bytes,
//! with no tree to keep.

use std::fmt;

use orthra_lex::{Kind, Token};

use crate::{
    Conventions, Host, Span, SpanKind,
    sweep::{Captured, Found, Sweep},
    tree_sitter_host::TreeSitterHost,
};

#[cfg(test)]
mod tests;

pub(crate) struct LexicalHost {
    like: &'static TreeSitterHost,
}

impl LexicalHost {
    /// The language `like` reads, read by the lexer from the rules its grammar has.
    pub(crate) const fn new(like: &'static TreeSitterHost) -> LexicalHost {
        LexicalHost { like }
    }

    /// The tree-sitter host of the same language: everything about it but where its prose is.
    pub(crate) fn like(&self) -> &'static TreeSitterHost {
        self.like
    }

    /// Its `lex.toml`.
    pub(crate) fn rules(&self) -> &'static str {
        self.like.lex().map_or("", |lex| lex.rules)
    }

    /// The spans of `tokens`, all of one language, read as that language's: its doc tags, its
    /// strings of one token, its template delimiters cut out.
    fn sweep(&self, text: &str, tokens: &[Token], out: &mut Vec<Span>) {
        let found = tokens
            .iter()
            .filter_map(|token| {
                let range = std::ops::Range::<usize>::from(token.range);
                let what = match token.kind {
                    Kind::Prose => Found::Span(SpanKind::Prose),
                    Kind::Comment => Found::Span(SpanKind::Comment),
                    Kind::Doc => Found::Span(SpanKind::DocComment),
                    Kind::String => Found::Span(SpanKind::String),
                    Kind::Value => Found::Span(SpanKind::Value),
                    Kind::Declaration => Found::Span(SpanKind::Declaration),
                    Kind::Skip => Found::Skip,
                    Kind::Test => Found::Test,
                };
                let trimmed = match what {
                    Found::Span(SpanKind::Declaration) => Sweep::name(text, range.clone()),
                    _ => Sweep::trimmed(text, range.clone()),
                }?;
                Some(Captured {
                    range: trimmed,
                    what,
                    pattern: 0,
                    piece: what == Found::Span(SpanKind::String) && Sweep::piece(text, range),
                })
            })
            .collect();
        let from = out.len();
        self.like.sweeper().sweep(text, found, out);
        self.like.cut_out(text, from, out);
    }
}

impl fmt::Debug for LexicalHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LexicalHost")
            .field("id", &self.like.id())
            .finish_non_exhaustive()
    }
}

impl Host for &'static LexicalHost {
    fn id(&self) -> &'static str {
        self.like.id()
    }

    fn language_ids(&self) -> &'static [&'static str] {
        self.like.language_ids()
    }

    fn file_names(&self) -> &'static [&'static str] {
        self.like.file_names()
    }

    fn extensions(&self) -> &'static [&'static str] {
        self.like.extensions()
    }

    fn conventions(&self) -> Conventions {
        self.like.conventions()
    }

    fn spans(&self, text: &str, out: &mut Vec<Span>) {
        let languages = crate::lexical_languages();
        let Some(index) = languages.index(self.id()) else {
            return;
        };
        let mut tokens: Vec<Token> = Vec::new();
        languages.scan(text, index, &mut tokens);
        // Each language's tokens are swept as that language's: a page's script by JavaScript's
        // rules, the PHP around a page by PHP's.
        // Each is swept on its own, its spans after its own spans only, and they are merged after.
        tokens.sort_by_key(|token| token.language);
        let from = out.len();
        let mut swept = Vec::new();
        for group in tokens.chunk_by(|a, b| a.language == b.language) {
            let host = crate::lexical_hosts()
                .get(usize::from(group[0].language))
                .unwrap_or(*self);
            swept.clear();
            host.sweep(text, group, &mut swept);
            out.extend_from_slice(&swept);
        }
        out[from..].sort_by_key(|span| (span.range.start(), span.range.end()));
    }

    fn health(&self) -> Result<(), String> {
        let languages = crate::lexical_languages();
        let index = languages
            .index(self.id())
            .ok_or_else(|| format!("{}: no lexical rules", self.id()))?;
        languages
            .rules(index)
            .map(|_| ())
            .map_err(|err| format!("lex.toml: {err}"))
    }

    fn vocabulary(&self) -> &'static str {
        self.like.vocabulary()
    }

    fn test_files(&self) -> &'static [&'static str] {
        self.like.test_files()
    }

    fn generated_files(&self) -> &'static [&'static str] {
        self.like.generated_files()
    }
}
