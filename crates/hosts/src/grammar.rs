//! A language as data: its ids and the files it claims, its text's conventions, its rules for the
//! lexer (`orthra-lex`), its own words, and where its tests and generated files are. Each host's
//! directory holds one, a `static`, which `lexical_host.rs` runs.

use crate::Conventions;
pub(crate) use crate::sweep::DocTags;

/// Everything a host is, apart from the code that runs it.
pub(crate) struct Grammar {
    pub(crate) id: &'static str,
    pub(crate) language_ids: &'static [&'static str],
    pub(crate) file_names: &'static [&'static str],
    pub(crate) extensions: &'static [&'static str],
    pub(crate) conventions: Conventions,
    /// Its rules for the lexer, and a sample of the language.
    pub(crate) lex: Lex,
    /// The host's `vocabulary.txt`: see [`crate::Host::vocabulary`].
    pub(crate) vocabulary: &'static str,
    /// See [`crate::Host::test_files`].
    pub(crate) test_files: &'static [&'static str],
    /// See [`crate::Host::generated_files`].
    pub(crate) generated_files: &'static [&'static str],
    /// What follows a tag in a doc comment: see [`DocTags`].
    pub(crate) doc_tags: DocTags,
    /// Whether a string of one token is a value rather than text ([`crate::SpanKind::Value`]).
    /// True for a data format, whose strings are names, versions and paths, and whose text has
    /// spaces.
    pub(crate) one_token_strings_are_values: bool,
    /// Delimiters of what a span's text holds that is none of the language's words, cut out of its
    /// prose, strings and comments: reStructuredText's ``literal`` and |substitution|, a
    /// template's `${...}`. An opening delimiter with no closing one in the span cuts the rest of
    /// it.
    pub(crate) cut: &'static [(&'static str, &'static str)],
}

/// A language's rules for the lexer, and a sample of every construct they read, in one file.
#[derive(Clone, Copy)]
pub(crate) struct Lex {
    /// The host's `lex.toml`.
    pub(crate) rules: &'static str,
    /// The host's `lex_sample.*`, which a test reads into spans.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) sample: &'static str,
}
