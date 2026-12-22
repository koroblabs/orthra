//! `repeated-word`: a word written twice in a row, `the the`, where one was meant. Most are written
//! across a line's end, where a reader's eye drops the second.
//!
//! Which words are told is a pack's `repeats`: those no sentence of its language writes twice.
//! Every other is quiet, since a repeat is often meant (`very very`, `long long`, `what it is is`,
//! `checked in in the first place`). On 101 000 files of crates' sources English's list tells 383
//! different repeats, and of 130 of them read one by one about three were meant (2026-12-22).
//!
//! It reads text, not words: segmentation makes no word of `of` or `to`, which are too short to be
//! judged by a dictionary. Only prose and comments, and not code between backticks.

use orthra_hosts::{Span, SpanKind};
use orthra_text::{TextRange, TextSize};

use crate::{Check, CheckCode, DocFacts, Finding};

#[cfg(test)]
mod tests;

#[derive(Debug)]
pub struct RepeatedWord;

impl Check for RepeatedWord {
    fn code(&self) -> CheckCode {
        CheckCode("repeated-word")
    }

    fn run(&self, facts: &DocFacts<'_>, out: &mut Vec<Finding>) {
        let repeats = facts.packs.iter().flat_map(|pack| pack.repeats());
        let Some(longest) = repeats.map(|word| word.len()).max() else {
            return;
        };
        let mut reader = Reader {
            text: facts.text,
            last: None,
            newlines: 0,
            marked: false,
            longest,
            in_code: false,
        };
        let mut previous: Option<Span> = None;
        for span in facts.spans {
            let read = matches!(
                span.kind,
                SpanKind::Prose | SpanKind::Comment | SpanKind::DocComment
            ) && !DocFacts::fixture(facts.strings, span.kind);
            if !read {
                previous = None;
                continue;
            }
            // A comment on every line is a span each: a sentence goes on from one to the next when
            // nothing but the comment's marker is between them.
            let goes_on = previous.is_some_and(|previous| {
                previous.kind == span.kind
                    && reader.passes(
                        previous.range.end().into(),
                        span.range.start().into(),
                        span.kind,
                    )
            });
            if !goes_on {
                reader.start_over();
            }
            previous = Some(*span);
            reader.read(*span, |first, second| {
                let word = &facts.text[second.clone()];
                if !facts.packs.iter().any(|pack| pack.repeats_wrongly(word)) {
                    return false;
                }
                let size = |at: usize| TextSize::try_from(at).expect("a document under 4 GiB");
                let range = TextRange::new(size(first.start), size(second.end));
                out.push(Finding {
                    range,
                    run: range,
                    code: self.code(),
                    // The first of the two, and across a line's end what starts the next line.
                    fixes: vec![facts.text[first.start..second.start].trim_end().to_owned()],
                });
                true
            });
        }
    }
}

type Bytes = std::ops::Range<usize>;

/// What was read last, kept from one span to the next.
struct Reader<'t> {
    text: &'t str,
    /// The last chunk, without what opens it: a bracket, a quote.
    last: Option<Bytes>,
    /// How many lines ended since.
    newlines: u32,
    /// The line's marker is read. It has one, so the dash in `/// -- are` is the sentence's.
    marked: bool,
    /// The most bytes a word told has.
    longest: usize,
    /// Inside backticks that have not closed.
    in_code: bool,
}

impl Reader<'_> {
    fn start_over(&mut self) {
        self.last = None;
        self.newlines = 0;
        self.in_code = false;
    }

    fn white_space(&mut self, byte: u8) {
        if byte == b'\n' {
            self.newlines += 1;
            self.marked = false;
        }
    }

    /// Whether `chunk` is what marks a line of a span of `kind`, read once a line.
    fn marks(&mut self, chunk: &[u8], kind: SpanKind) -> bool {
        let marks = self.newlines > 0 && !self.marked && is_marker(chunk, kind);
        self.marked |= marks;
        marks
    }

    /// Reads what is between two spans, and whether a sentence goes on across it: white space, and
    /// what marks a comment's next line.
    fn passes(&mut self, from: usize, to: usize, kind: SpanKind) -> bool {
        let bytes = self.text.as_bytes();
        let mut at = from;
        while at < to {
            if bytes[at].is_ascii_whitespace() {
                self.white_space(bytes[at]);
                at += 1;
                continue;
            }
            let end = Self::chunk_end(bytes, at, to);
            if !self.marks(&bytes[at..end], kind) {
                return false;
            }
            at = end;
        }
        true
    }

    fn chunk_end(bytes: &[u8], from: usize, to: usize) -> usize {
        bytes[from..to]
            .iter()
            .position(u8::is_ascii_whitespace)
            .map_or(to, |len| from + len)
    }

    /// Reads a span, telling `found` of each word written twice, which answers whether it is one to
    /// report. Every byte of prose is read here on every keystroke, so a byte of a word costs one
    /// comparison, and a backtick two.
    fn read(&mut self, span: Span, mut found: impl FnMut(&Bytes, &Bytes) -> bool) {
        let from = usize::from(span.range.start());
        let mut start = from;
        let mut ticks = 0;
        for (at, &byte) in self.text[span.range].as_bytes().iter().enumerate() {
            if byte > b' ' {
                ticks += usize::from(byte == b'`');
            } else if byte.is_ascii_whitespace() {
                let at = from + at;
                if start < at {
                    self.chunk(start..at, ticks, span.kind, &mut found);
                    ticks = 0;
                }
                self.white_space(byte);
                start = at + 1;
            }
        }
        let end = usize::from(span.range.end());
        if start < end {
            self.chunk(start..end, ticks, span.kind, &mut found);
        }
    }

    /// Reads a chunk of a span of `kind`, what is between two white spaces, with its backticks.
    fn chunk(
        &mut self,
        chunk: Bytes,
        ticks: usize,
        kind: SpanKind,
        found: &mut impl FnMut(&Bytes, &Bytes) -> bool,
    ) {
        let bytes = self.text.as_bytes();
        if self.newlines > 0 {
            if self.marks(&bytes[chunk.clone()], kind) {
                return;
            }
            // An empty line ends a paragraph, and code left open in it.
            if self.newlines > 1 {
                self.start_over();
            }
        }
        let code = self.in_code || ticks > 0;
        self.in_code ^= ticks % 2 == 1;
        let last = self.last.take();
        let repeated = !code
            && last
                .and_then(|first| Some((self.again(&first, &chunk)?, first)))
                .is_some_and(|(second, first)| found(&first, &second));
        self.newlines = 0;
        // Of three in a row the third is told once the second is gone: two findings over one word
        // are two edits of it.
        if code || repeated {
            return;
        }
        // Most chunks open with a letter, and nothing before it.
        let opens = if bytes[chunk.start].is_ascii_alphanumeric() {
            0
        } else {
            self.text[chunk.clone()]
                .find(|c| !OPENERS.contains(&c))
                .unwrap_or_default()
        };
        // One longer than any word told is never the first of two.
        self.last = (chunk.len() <= self.longest + opens).then_some(chunk.start + opens..chunk.end);
    }

    /// The word of `chunk` when it is the one at `first` again: in lower case, a capital starting
    /// only the first (`The the`), with one space between them or a line's end. More space is a
    /// table's or a drawing's: `yes   yes`.
    fn again(&self, first: &Bytes, chunk: &Bytes) -> Option<Bytes> {
        let bytes = self.text.as_bytes();
        let (one, two) = (&bytes[first.clone()], &bytes[chunk.clone()]);
        // Most chunks differ in their first letter.
        let same_start = one.first()?.eq_ignore_ascii_case(two.first()?)
            && !two[0].is_ascii_uppercase()
            && (one[0] == two[0] || one.len() > 1);
        if !same_start || two.len() < one.len() || one[1..] != two[1..one.len()] {
            return None;
        }
        let spaced = if self.newlines == 0 {
            chunk.start == first.end + 1 && bytes[first.end] == b' '
        } else {
            bytes[first.end].is_ascii_whitespace() && bytes[chunk.start - 1].is_ascii_whitespace()
        };
        // Ended by its punctuation, and not going on into markup or code: `the the_name`.
        let word = chunk.start..chunk.start + one.len();
        let ended = self.text[word.end..chunk.end]
            .chars()
            .all(|c| CLOSERS.contains(&c))
            && bytes.get(chunk.end).is_none_or(u8::is_ascii_whitespace);
        (spaced && ended).then_some(word)
    }
}

const OPENERS: &[char] = &['(', '[', '"', '\'', '“', '‘', '«'];
const CLOSERS: &[char] = &[
    ',', '.', ';', ':', '!', '?', ')', ']', '"', '\'', '”', '’', '»', '…',
];

/// What a comment's line starts with, `//`, `///`, `*`, `#`, `--`, and a quoted paragraph's in prose,
/// `>`. Prose has no other: a line of it starts with a dash of the sentence's own, or a list's item,
/// which is no sentence going on, as a comment's single dash is.
fn is_marker(chunk: &[u8], kind: SpanKind) -> bool {
    match kind {
        SpanKind::Prose => chunk == b">",
        _ => chunk.len() <= 3 && chunk != b"-" && chunk.iter().all(|b| b"/*#!;%->".contains(b)),
    }
}
