//! A host read by the lexer (`orthra-lex`) from its language's `lex.toml`: every language's but
//! plain text's, Markdown's, a commit message's and Java properties'. Everything else about the
//! language, its ids, extensions, conventions, vocabulary and doc tags, is its [`Grammar`]'s. Its
//! tokens go through the sweep (`sweep.rs`).
//!
//! The lexer reads a document whole on a cold check, one pass over the bytes, and on a keystroke
//! again only around the edit, from the state it kept at a line before it (`orthra_lex::Lexed`).

use std::fmt;

use orthra_lex::{Kind, Token};

use crate::{
    Conventions, Host, Span, SpanKind,
    grammar::Grammar,
    parsed::Parsed,
    sweep::{Captured, Found, Sweep},
};

#[cfg(test)]
mod tests;

pub(crate) struct LexicalHost {
    grammar: &'static Grammar,
}

impl LexicalHost {
    pub(crate) const fn new(grammar: &'static Grammar) -> LexicalHost {
        LexicalHost { grammar }
    }

    /// Its `lex.toml`.
    pub(crate) fn rules(&self) -> &'static str {
        self.grammar.lex.rules
    }

    /// Its `lex_sample.*`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn sample(&self) -> &'static str {
        self.grammar.lex.sample
    }

    fn sweeper(&self) -> Sweep {
        Sweep {
            doc_tags: self.grammar.doc_tags,
            one_token_strings_are_values: self.grammar.one_token_strings_are_values,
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
        self.cut_out(text, from, out);
    }

    /// Cuts the regions between [`Grammar::cut`]'s delimiters out of the prose, string and comment
    /// spans from `from` on, keeping each piece around them that is not only whitespace. A
    /// template language lives inside the text of the markup it is written in: `{% endblock %}`
    /// read as a word was most of what Django's and Flask's templates reported (2026-11-08).
    fn cut_out(&self, text: &str, from: usize, out: &mut Vec<Span>) {
        let cut = self.grammar.cut;
        if cut.is_empty() {
            return;
        }
        let swept = out.split_off(from);
        for span in swept {
            if !matches!(
                span.kind,
                SpanKind::Prose | SpanKind::String | SpanKind::Comment
            ) {
                out.push(span);
                continue;
            }
            let (start, end) = (
                usize::from(span.range.start()),
                usize::from(span.range.end()),
            );
            let mut at = start;
            let mut piece = start;
            while at < end {
                let rest = &text[at..end];
                let Some((offset, (open_len, close))) = cut
                    .iter()
                    .filter_map(|(open, close)| rest.find(open).map(|i| (i, (open.len(), *close))))
                    .min_by_key(|(i, _)| *i)
                else {
                    break;
                };
                let open_at = at + offset;
                let resume = text[open_at + open_len..end]
                    .find(close)
                    .map_or(end, |i| open_at + open_len + i + close.len());
                Self::keep(text, piece..open_at, span.kind, out);
                piece = resume;
                at = resume;
            }
            Self::keep(text, piece..end, span.kind, out);
        }
    }

    /// `range` as a span of `kind`, without the whitespace at its ends, unless nothing is left.
    fn keep(text: &str, range: std::ops::Range<usize>, kind: SpanKind, out: &mut Vec<Span>) {
        if let Some(range) = Sweep::trimmed(text, range) {
            out.push(Span { range, kind });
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

impl fmt::Debug for LexicalHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LexicalHost")
            .field("id", &self.grammar.id)
            .finish_non_exhaustive()
    }
}

impl Host for &'static LexicalHost {
    fn id(&self) -> &'static str {
        self.grammar.id
    }

    fn language_ids(&self) -> &'static [&'static str] {
        self.grammar.language_ids
    }

    fn file_names(&self) -> &'static [&'static str] {
        self.grammar.file_names
    }

    fn extensions(&self) -> &'static [&'static str] {
        self.grammar.extensions
    }

    fn conventions(&self) -> Conventions {
        self.grammar.conventions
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
        self.grammar.vocabulary
    }

    fn test_files(&self) -> &'static [&'static str] {
        self.grammar.test_files
    }

    fn generated_files(&self) -> &'static [&'static str] {
        self.grammar.generated_files
    }
}
