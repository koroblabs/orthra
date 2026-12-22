//! A word's verdict, and why: every rule that can accept a word, in the order a check asks them.
//!
//! The same function answers a check and `orthra explain`, so what explain says decided a word is
//! what decided it.

use std::{borrow::Cow, cell::OnceCell};

use orthra_hosts::SpanKind;
use orthra_lexicon::{Lexicon, Verdict};
use orthra_packs::Packs;
use orthra_segment::Word;
use orthra_text::{TextRange, TextSize, script::Script};
use rustc_hash::FxHashSet;

/// Which rule decided a word's verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// A words file lists it: the project's `.orthra/words.txt`, or the user's.
    WordsFile,
    /// The file's own `orthra: ignore` directive lists it, or it is part of the directive.
    Directive,
    /// It is a word of the file's language: `async`, `usize` in Rust.
    HostVocabulary,
    /// The run it was cut from is a word: `Postgre` out of `PostgreSQL`.
    WholeRun,
    /// Two common words joined, where code joins words: `statuscode` in a string or a name.
    Compound,
    /// This file declares it, and this is not the declaration.
    DeclaredHere,
    /// The project declares it, in a manifest or another file, and this is not the declaration.
    DeclaredByProject,
    /// The packs said so: a dictionary, a vocabulary, a rare word, a known typo, or nothing.
    Packs,
}

impl Why {
    /// Whether a person or the host listed the word, rather than a rule finding it: what a list
    /// names is meant as written (`DocFacts::listed`).
    pub(crate) fn is_listed(self) -> bool {
        matches!(self, Why::WordsFile | Why::Directive | Why::HostVocabulary)
    }
}

/// Everything a verdict reads beyond the word itself, for one document.
pub(crate) struct Judge<'a> {
    pub(crate) packs: &'a Packs,
    pub(crate) words_files: &'a FxHashSet<Box<str>>,
    pub(crate) directives: &'a Directives,
    pub(crate) host_words: Option<&'a FxHashSet<Box<str>>>,
    /// This document's declarations, read now and never kept: see `Engine::declared`.
    /// What the document declares, by [`local_hash`].
    pub(crate) local: &'a FxHashSet<u64>,
    pub(crate) declared: &'a FxHashSet<Box<str>>,
}

impl Judge<'_> {
    /// The verdict on `word`, found in a span of kind `place`, and the rule that gave it.
    pub(crate) fn verdict(
        &self,
        lexicon: &mut Lexicon,
        text: &str,
        word: &Word,
        place: SpanKind,
    ) -> (Verdict, Why) {
        // Most words are lower case already: borrow them, and allocate only for the rest.
        let written = unescaped(&text[word.range]);
        let lower: Cow<'_, str> = if written.chars().any(char::is_uppercase) {
            written.to_lowercase().into()
        } else {
            Cow::Borrowed(&*written)
        };
        // A words file's words, the file's own `orthra: ignore` list, and the host's words are
        // words wherever they are written. So is the directive itself. What a person listed is a
        // word in every part of a run it names whole: `TruStage` is cut in two, its first part
        // alone is a known typo of `true`, and a list can only name what it was written as.
        // The run is lower-cased only for a word cut from one that a list does not name itself.
        // Both are compared in the form the packs check a word in, whatever its apostrophe.
        let form = self.packs.normalized(word.script, &lower);
        let run = OnceCell::new();
        let listed = |list: &FxHashSet<Box<str>>| {
            list.contains(&*form)
                || word.run != word.range
                    && !list.is_empty()
                    && list.contains(&**run.get_or_init(|| {
                        let lower = unescaped(&text[word.run]).to_lowercase();
                        self.packs.normalized(word.script, &lower).into_owned()
                    }))
        };
        if listed(self.words_files) {
            return (Verdict::Correct, Why::WordsFile);
        }
        if listed(&self.directives.words) || self.directives.covers(word.range) {
            return (Verdict::Correct, Why::Directive);
        }
        if self.host_words.is_some_and(|words| words.contains(&*lower)) {
            return (Verdict::Correct, Why::HostVocabulary);
        }
        let packs = self.packs;
        // A run a pack accepts whole is accepted in every part: `PostgreSQL` is a word, and
        // `Postgre` cut out of it is not a typo.
        if word.run != word.range {
            let id = lexicon.intern(&unescaped(&text[word.run]));
            if lexicon.verdict(id, |written| judge(packs, word.script, written)) == Verdict::Correct
            {
                return (Verdict::Correct, Why::WholeRun);
            }
        }
        let id = lexicon.intern(&written);
        let verdict = lexicon.verdict(id, |written| judge(packs, word.script, written));
        // What the project declares is accepted everywhere but at a declaration, which is still
        // held to known typos: a typo declared once is reported once, where it was written. And
        // only an unknown word is: a known typo the project declares, in a test's `fn
        // fix_recieve`, would otherwise be accepted in every file of it (`CLAUDE.md` §5).
        if verdict == Verdict::Unknown && place != SpanKind::Declaration {
            if self.local.contains(&local_hash(&lower)) {
                return (Verdict::Correct, Why::DeclaredHere);
            }
            if self.declared.contains(&*lower) {
                return (Verdict::Correct, Why::DeclaredByProject);
            }
        }
        // Two common words joined, where code joins words: a name's part, code between backticks, a
        // string or a value. Prose and comments write `everytime` for `every time`.
        if verdict == Verdict::Unknown
            && (word.code || matches!(place, SpanKind::String | SpanKind::Value))
            && self.packs.compound(word.script, &lower)
        {
            return (Verdict::Correct, Why::Compound);
        }
        (verdict, Why::Packs)
    }
}

/// The names `words` declares in `text`, lower-cased.
/// `word` as what a document declares is looked up: unescaped and lower-cased, as
/// [`Judge::verdict`] reads it.
pub(crate) fn lowered<'t>(text: &'t str, word: &Word) -> Cow<'t, str> {
    let written = unescaped(&text[word.range]);
    if written.chars().any(char::is_uppercase) {
        written.to_lowercase().into()
    } else {
        written
    }
}

/// What the document declares, each name lower-cased and hashed: a set of the names themselves
/// cost a keystroke in helix's `languages.toml`, thousands of keys, 0.25 ms of allocating them
/// (2026-11-30). Two names of one hash, one in some 10^12 for a file of thousands, would let a
/// word stand for the other, as the project lexicon's hashed words would (`CLAUDE.md` §3).
pub(crate) fn local_declarations(
    text: &str,
    words: &[Word],
    places: &[SpanKind],
) -> FxHashSet<u64> {
    words
        .iter()
        .zip(places)
        .filter(|(_, place)| **place == SpanKind::Declaration)
        .map(|(word, _)| {
            let written = &text[word.range];
            if written.chars().any(char::is_uppercase) {
                local_hash(&written.to_lowercase())
            } else {
                local_hash(written)
            }
        })
        .collect()
}

/// A lower-cased name's hash, as [`local_declarations`] keeps it.
pub(crate) fn local_hash(lower: &str) -> u64 {
    use std::hash::BuildHasher;
    rustc_hash::FxBuildHasher.hash_one(lower)
}

/// What a file says to ignore: `orthra: ignore qzxv frobnicate`, in a comment anywhere in it. The
/// file says it, so its findings stay a function of its text (`CLAUDE.md` §1.2).
pub const IGNORE_DIRECTIVE: &str = "orthra: ignore";

/// What follows [`IGNORE_DIRECTIVE`] in a directive that ignores every word of the line after it,
/// whatever the words: `// orthra: ignore-next-line`.
pub const NEXT_LINE: &str = "-next-line";

/// A file's ignore directives: the words they list, and where they are written.
#[derive(Default)]
pub(crate) struct Directives {
    words: FxHashSet<Box<str>>,
    /// Each directive from its start to the end of its line: never prose, whatever it says.
    lines: Vec<(TextSize, TextSize)>,
}

/// A listed word as it is looked up: lower-cased, in the form the packs for its script check it in.
pub(crate) fn listed_form(packs: &Packs, word: &str) -> Box<str> {
    let lower = word.to_lowercase();
    packs
        .normalized(Script::of(&lower), &lower)
        .into_owned()
        .into_boxed_str()
}

/// cspell's markers, as Code Spell Checker writes them in a comment, matched ignoring case and a
/// space allowed after the colon: `cSpell: ignore`.
const CSPELL: &[&str] = &["cspell:", "spell-checker:", "spellchecker:"];

impl Directives {
    pub(crate) fn read(text: &str, packs: &Packs) -> Directives {
        let mut directives = Directives::default();
        directives.read_cspell(text, packs);
        // Most files have none, and are read past with one search, by `memchr`'s vectors:
        // `str::match_indices` read phrost's 345 KB `08-types.md` in 0.3 ms (2026-11-30).
        for at in memchr::memmem::find_iter(text.as_bytes(), IGNORE_DIRECTIVE.as_bytes()) {
            let rest = &text[at + IGNORE_DIRECTIVE.len()..];
            let line = rest.split('\n').next().unwrap_or_default();
            let end = at + IGNORE_DIRECTIVE.len() + line.len();
            if let (Ok(start), Ok(end)) = (TextSize::try_from(at), TextSize::try_from(end)) {
                directives.lines.push((start, end));
            }
            // `orthra: ignore-next-line`: the line after it is the directive's too, whole.
            if line.starts_with(NEXT_LINE) {
                let next = (end + 1).min(text.len());
                let next_end = text[next..].find('\n').map_or(text.len(), |at| next + at);
                if let (Ok(start), Ok(end)) =
                    (TextSize::try_from(next), TextSize::try_from(next_end))
                {
                    directives.lines.push((start, end));
                }
                continue;
            }
            directives.words.extend(
                line.split(|c: char| c.is_whitespace() || c == ',')
                    .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
                    .filter(|word| word.chars().any(char::is_alphabetic))
                    .map(|word| listed_form(packs, word)),
            );
        }
        directives
    }

    /// What cspell's directives say, for a project that moved from it: `cspell:ignore` and
    /// `cspell:words` list words, `cspell:disable-next-line` and `cspell:disable-line` ignore a
    /// line, and `cspell:disable` ignores everything up to the next `cspell:enable`. Most files
    /// have none, and are read past with one search for what every marker holds.
    fn read_cspell(&mut self, text: &str, packs: &Packs) {
        let mut disabled: Option<usize> = None;
        for found in memchr::memmem::find_iter(text.as_bytes(), b"pell") {
            let Some((at, rest)) = CSPELL.iter().find_map(|marker| {
                // `pell` is the third byte of `spell`, so the marker starts before it.
                let start = found.checked_sub(marker.find("pell")?)?;
                let candidate = text.get(start..start + marker.len())?;
                candidate
                    .eq_ignore_ascii_case(marker)
                    .then(|| (start, text[start + marker.len()..].trim_start_matches(' ')))
            }) else {
                continue;
            };
            let line_end = rest
                .find('\n')
                .map_or(text.len(), |i| text.len() - rest.len() + i);
            let line = &text[text.len() - rest.len()..line_end];
            let span = span_of;
            let word = line.split_whitespace().next().unwrap_or_default();
            let lower = word.to_ascii_lowercase();
            self.lines.extend(span(at, line_end));
            match lower.as_str() {
                "ignore" | "words" | "ignorewords" => self.words.extend(
                    line[word.len()..]
                        .split(|c: char| c.is_whitespace() || c == ',')
                        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
                        .filter(|word| word.chars().any(char::is_alphabetic))
                        .map(|word| listed_form(packs, word)),
                ),
                "disable-next-line" => {
                    let next = (line_end + 1).min(text.len());
                    let next_end = text[next..].find('\n').map_or(text.len(), |i| next + i);
                    self.lines.extend(span(next, next_end));
                }
                "disable-line" => {
                    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
                    self.lines.extend(span(start, line_end));
                }
                "disable" => {
                    disabled.get_or_insert(at);
                }
                "enable" => {
                    if let Some(from) = disabled.take() {
                        self.lines.extend(span(from, line_end));
                    }
                }
                _ => {}
            }
        }
        if let Some(from) = disabled {
            self.lines.extend(span_of(from, text.len()));
        }
    }

    /// Whether the file has none.
    pub(crate) fn is_empty(&self) -> bool {
        self.words.is_empty() && self.lines.is_empty()
    }

    /// Whether what starts at `at` is in a directive, or on a line one ignores: no check reports it.
    pub(crate) fn silences(&self, at: TextSize) -> bool {
        self.lines
            .iter()
            .any(|(start, end)| *start <= at && at < *end)
    }

    /// Whether `range` is inside a directive, or the line after an `ignore-next-line`.
    fn covers(&self, range: TextRange) -> bool {
        self.lines
            .iter()
            .any(|(start, end)| *start <= range.start() && range.end() <= *end)
    }
}

fn span_of(from: usize, to: usize) -> Option<(TextSize, TextSize)> {
    Some((TextSize::try_from(from).ok()?, TextSize::try_from(to).ok()?))
}

/// A word as a pack reads it: `didn\'t`, segmented from a single-quoted string, is `didn't`.
fn unescaped(written: &str) -> Cow<'_, str> {
    if written.contains('\\') {
        written.replace("\\'", "'").replace("\\’", "’").into()
    } else {
        written.into()
    }
}

/// What the packs for `script` say about `word`. A dictionary's acceptance outranks the typo list:
/// a word the dictionary knows is a word, and reporting it would be noise, unless the typo list has
/// it and the frequencies do not (`withing`), which [`orthra_packs::Pack::accepts`] answers. A rare word, from the
/// larger dictionary, is the other way round: SCOWL's own notes warn that its uncommon words are
/// often misspellings of common ones, so the typo list outranks it. On the typo sample, accepting
/// rare words as dictionary words lost 0.2 and 0.6 points of recall; 137 known typos were among them.
fn judge(packs: &Packs, script: Script, word: &str) -> Verdict {
    let mut asked = false;
    for pack in packs.for_script(script) {
        asked = true;
        if pack.accepts(word) {
            return Verdict::Correct;
        }
    }
    if !asked {
        return Verdict::NotChecked;
    }
    if packs
        .for_script(script)
        .any(|pack| pack.known_typo(word).is_some())
    {
        Verdict::KnownTypo
    } else if packs.for_script(script).any(|pack| pack.accepts_rare(word)) {
        Verdict::Correct
    } else {
        Verdict::Unknown
    }
}
