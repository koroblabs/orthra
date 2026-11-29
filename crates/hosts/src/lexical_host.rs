//! A host read by the lexer (`orthra-lex`) from its language's `lex.toml`, in place of tree-sitter
//! and its `spell.scm`. Everything else about the language, its ids, extensions, conventions,
//! vocabulary and doc tags, is its tree-sitter host's while both engines exist, so the two read a
//! file differently only where they find its prose differently. Its captures go through the same
//! sweep as a query's (`sweep.rs`).
//!
//! The lexer reads a document whole on a cold check, one pass over the bytes, and on a keystroke
//! again only around the edit, from the state it kept at a line before it (`orthra_lex::Lexed`).

use std::fmt;

use orthra_lex::{Kind, Token};

use crate::{
    Conventions, Host, Span, SpanKind,
    parsed::Parsed,
    sweep::{Captured, DocTags, Found, Sweep},
    tree_sitter_host::{Lex, TreeSitterHost},
};

#[cfg(test)]
mod tests;

pub(crate) struct LexicalHost {
    source: Source,
}

#[derive(Clone, Copy)]
enum Source {
    /// A language tree-sitter reads too: its host is this one's in everything but where its prose
    /// is, and the two are held to the same spans.
    Like(&'static TreeSitterHost),
    /// A language only the lexer reads: a template language, Twig's, with no grammar.
    Own(&'static LexicalGrammar),
}

/// Everything a language only the lexer reads is, as data: a tree-sitter host's grammar, with its
/// rules for the lexer in place of a grammar and a query.
pub(crate) struct LexicalGrammar {
    pub(crate) id: &'static str,
    pub(crate) language_ids: &'static [&'static str],
    pub(crate) file_names: &'static [&'static str],
    pub(crate) extensions: &'static [&'static str],
    pub(crate) conventions: Conventions,
    /// Its rules and its sample, which its own test reads.
    pub(crate) lex: Lex,
    pub(crate) vocabulary: &'static str,
    pub(crate) test_files: &'static [&'static str],
    pub(crate) generated_files: &'static [&'static str],
    pub(crate) doc_tags: DocTags,
    pub(crate) one_token_strings_are_values: bool,
}

impl LexicalHost {
    /// The language `like` reads, read by the lexer from the rules its grammar has.
    pub(crate) const fn new(like: &'static TreeSitterHost) -> LexicalHost {
        LexicalHost {
            source: Source::Like(like),
        }
    }

    /// A language only the lexer reads.
    pub(crate) const fn own(grammar: &'static LexicalGrammar) -> LexicalHost {
        LexicalHost {
            source: Source::Own(grammar),
        }
    }

    /// The tree-sitter host of the same language, if tree-sitter reads it: everything about it
    /// but where its prose is.
    pub(crate) fn like(&self) -> Option<&'static TreeSitterHost> {
        match self.source {
            Source::Like(like) => Some(like),
            Source::Own(_) => None,
        }
    }

    fn lex(&self) -> Option<Lex> {
        match self.source {
            Source::Like(like) => like.lex(),
            Source::Own(grammar) => Some(grammar.lex),
        }
    }

    /// Its `lex.toml`.
    pub(crate) fn rules(&self) -> &'static str {
        self.lex().map_or("", |lex| lex.rules)
    }

    /// Its `lex_sample.*`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn sample(&self) -> &'static str {
        self.lex().map_or("", |lex| lex.sample)
    }

    fn sweeper(&self) -> Sweep {
        match self.source {
            Source::Like(like) => like.sweeper(),
            Source::Own(grammar) => Sweep {
                doc_tags: grammar.doc_tags,
                one_token_strings_are_values: grammar.one_token_strings_are_values,
            },
        }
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
        self.sweeper().sweep(text, found, out);
        if let Source::Like(like) = self.source {
            like.cut_out(text, from, out);
        }
    }
}

impl LexicalHost {
    /// The spans of `tokens`, each language's swept as that language's.
    fn swept(&self, text: &str, mut tokens: Vec<Token>, out: &mut Vec<Span>) {
        // Each language's tokens are swept as that language's: a page's script by JavaScript's
        // rules, the PHP around a page by PHP's.
        // Each is swept on its own, its spans after its own spans only, and they are merged after.
        tokens.sort_by_key(|token| token.language);
        let from = out.len();
        let mut swept = Vec::new();
        for group in tokens.chunk_by(|a, b| a.language == b.language) {
            let host = crate::lexical_hosts()
                .get(usize::from(group[0].language))
                .unwrap_or(self);
            swept.clear();
            host.sweep(text, group, &mut swept);
            out.extend_from_slice(&swept);
        }
        out[from..].sort_by_key(|span| (span.range.start(), span.range.end()));
    }
}

/// What a host's grammar says, from tree-sitter's host or the lexer's own.
macro_rules! said {
    ($host:expr, $field:ident) => {
        match $host.source {
            Source::Like(like) => like.$field(),
            Source::Own(grammar) => grammar.$field,
        }
    };
}

impl fmt::Debug for LexicalHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LexicalHost")
            .field("id", &said!(self, id))
            .finish_non_exhaustive()
    }
}

impl Host for &'static LexicalHost {
    fn id(&self) -> &'static str {
        said!(self, id)
    }

    fn language_ids(&self) -> &'static [&'static str] {
        said!(self, language_ids)
    }

    fn file_names(&self) -> &'static [&'static str] {
        said!(self, file_names)
    }

    fn extensions(&self) -> &'static [&'static str] {
        said!(self, extensions)
    }

    fn conventions(&self) -> Conventions {
        said!(self, conventions)
    }

    fn spans(&self, text: &str, out: &mut Vec<Span>) {
        let languages = crate::lexical_languages();
        let Some(index) = languages.index(self.id()) else {
            return;
        };
        let mut tokens: Vec<Token> = Vec::new();
        languages.scan(text, index, &mut tokens);
        self.swept(text, tokens, out);
    }

    /// [`Host::spans`], the lexer reading again only around the edits the document was told of
    /// since its last check: the same spans, as `incremental == from-scratch` holds them.
    fn spans_reusing(&self, text: &str, parsed: &mut Parsed, out: &mut Vec<Span>) {
        let languages = crate::lexical_languages();
        let Some(index) = languages.index(self.id()) else {
            return;
        };
        let id = self.id();
        let mut lexed = parsed
            .lexed
            .take()
            .filter(|(host, _)| *host == id)
            .map(|(_, lexed)| lexed)
            .unwrap_or_default();
        parsed.kept = None;
        let mut tokens: Vec<Token> = Vec::new();
        languages.scan_kept(text, index, &mut lexed, &mut tokens);
        parsed.lexed = Some((id, lexed));
        self.swept(text, tokens, out);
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
        said!(self, vocabulary)
    }

    fn test_files(&self) -> &'static [&'static str] {
        said!(self, test_files)
    }

    fn generated_files(&self) -> &'static [&'static str] {
        said!(self, generated_files)
    }
}
