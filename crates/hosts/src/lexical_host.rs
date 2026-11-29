//! A host read by the lexer (`orthra-lex`) from its language's `lex.toml`, in place of tree-sitter
//! and its `spell.scm`. Everything else about the language, its ids, extensions, conventions,
//! vocabulary and doc tags, is its tree-sitter host's while both engines exist, so the two read a
//! file differently only where they find its prose differently. Its captures go through the same
//! sweep as a query's (`sweep.rs`).
//!
//! The lexer reads a document whole on every check, keystrokes included: one pass over the bytes,
//! with no tree to keep.

use std::{fmt, sync::OnceLock};

use orthra_lex::{Kind, Rules, Token};

use crate::{
    Conventions, Host, Span, SpanKind,
    sweep::{Captured, Found, Sweep},
    tree_sitter_host::TreeSitterHost,
};

#[cfg(test)]
mod tests;

pub(crate) struct LexicalHost {
    like: &'static TreeSitterHost,
    rules: &'static str,
    loaded: OnceLock<Result<Rules, String>>,
}

impl LexicalHost {
    /// The language `like` reads, read by the lexer from `rules`.
    pub(crate) const fn new(like: &'static TreeSitterHost, rules: &'static str) -> LexicalHost {
        LexicalHost {
            like,
            rules,
            loaded: OnceLock::new(),
        }
    }

    fn rules(&self) -> Result<&Rules, &str> {
        self.loaded
            .get_or_init(|| Rules::parse(self.rules).map_err(|err| format!("lex.toml: {err}")))
            .as_ref()
            .map_err(String::as_str)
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
        let Ok(rules) = self.rules() else {
            return;
        };
        let mut tokens: Vec<Token> = Vec::new();
        orthra_lex::scan(text, rules, &mut tokens);
        let found = tokens
            .into_iter()
            .filter_map(|token| {
                let range = std::ops::Range::<usize>::from(token.range);
                let what = match token.kind {
                    Kind::Comment => Found::Span(SpanKind::Comment),
                    Kind::Doc => Found::Span(SpanKind::DocComment),
                    Kind::String => Found::Span(SpanKind::String),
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

    fn health(&self) -> Result<(), String> {
        self.rules().map(|_| ()).map_err(str::to_owned)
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
