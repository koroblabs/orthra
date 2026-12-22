//! The check registry and every built-in check, one module each.
//!
//! A check reads facts the engine has already computed for the document and never walks the
//! document itself; the cost of a pass is the number of distinct projections, not the number of
//! checks (`docs/01-architecture.md` §5).
//!
//! **One finding per site.** When two checks claim the same range, the one earlier in [`builtin`]
//! wins, and that order is the registry's, not a `match` anybody has to remember to extend.

use std::fmt;

use orthra_hosts::{Span, SpanKind};
use orthra_lexicon::Verdict;
use orthra_packs::Packs;
use orthra_segment::Word;
use orthra_text::TextRange;

pub mod inconsistent_spelling;
pub mod known_typo;
pub mod mixed_script;
pub mod repeated_word;
pub mod unknown_word;
pub mod wrong_layout;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CheckCode(pub &'static str);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub range: TextRange,
    pub code: CheckCode,
    /// The exact fixes, best first, when the finding knows them. Suggestions are not this: they are
    /// computed for one word, on request (`docs/01-architecture.md` §8).
    pub fixes: Vec<String>,
    /// The run the finding's word was cut from: what a words file or a directive lists to accept
    /// it, `TruStage` for its first part. Equal to `range` for a word not cut from one.
    pub run: TextRange,
}

/// What a check may read about one document.
#[derive(Debug, Clone, Copy)]
pub struct DocFacts<'a> {
    pub text: &'a str,
    /// Every span the host found, in order: for a check of what segmentation makes no word of.
    pub spans: &'a [Span],
    pub words: &'a [Word],
    /// One per word, in the same order.
    pub verdicts: &'a [Verdict],
    /// The kind of span each word was found in, in the same order.
    pub places: &'a [SpanKind],
    /// One per word, in the same order: whether a words file, an `orthra: ignore` directive or the
    /// host's own words accepted it, rather than the packs. A person listed it, so it is meant as
    /// written.
    pub listed: &'a [bool],
    /// What the document's strings are, read off its path.
    pub strings: Strings,
    pub packs: &'a Packs,
}

/// What a document's string literals are, by its path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strings {
    /// Text somebody reads, checked as prose is.
    Text,
    /// A test file's: fixtures rather than text anybody reads. `$ti@scalar@tle` in a phrost test
    /// is a marker, not a typo.
    TestData,
    /// A translation's, into a language no enabled pack speaks: `locales/de.json` without German.
    /// Checked as English, its words would all be wrong.
    Foreign,
}

impl DocFacts<'_> {
    /// Whether word `i` is code rather than prose: a declared name, an identifier part, code in
    /// backticks, or a value. Code is held to known typos only (`docs/03-roadmap.md` open
    /// question 7).
    pub fn is_code(&self, i: usize) -> bool {
        Self::code(&self.words[i], self.places[i])
    }

    /// [`DocFacts::is_code`], for a word found in a span of kind `place`.
    pub fn code(word: &Word, place: SpanKind) -> bool {
        word.code || matches!(place, SpanKind::Declaration | SpanKind::Value)
    }

    /// Whether word `i` is in a string that is not text: test data, or a translation into a
    /// language no pack speaks. Not checked at all, not even for known typos, because a test's data
    /// is often a typo on purpose (orthra's own fixtures spell `recieve`), and a German word is not
    /// an English typo. A translation's text is its markup's prose too, an Android `strings.xml`'s.
    /// A comment in such a file is still prose.
    pub fn is_fixture(&self, i: usize) -> bool {
        Self::fixture(self.strings, self.places[i])
    }

    /// [`DocFacts::is_fixture`], for a word found in a span of kind `place`.
    pub fn fixture(strings: Strings, place: SpanKind) -> bool {
        match strings {
            Strings::Text => false,
            Strings::TestData => matches!(place, SpanKind::String | SpanKind::Value),
            Strings::Foreign => {
                matches!(place, SpanKind::String | SpanKind::Value | SpanKind::Prose)
            }
        }
    }
}

pub trait Check: Send + Sync + fmt::Debug {
    fn code(&self) -> CheckCode;
    fn run(&self, facts: &DocFacts<'_>, out: &mut Vec<Finding>);
}

/// Every built-in check, in precedence order.
pub fn builtin() -> Vec<Box<dyn Check>> {
    vec![
        Box::new(known_typo::KnownTypo),
        Box::new(mixed_script::MixedScript),
        // Before unknown-word: a word that is another layout's word is that finding at its site.
        Box::new(wrong_layout::WrongLayout),
        Box::new(unknown_word::UnknownWord),
        Box::new(inconsistent_spelling::InconsistentSpelling),
        Box::new(repeated_word::RepeatedWord),
    ]
}
