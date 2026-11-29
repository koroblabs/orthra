//! What the engine keeps of an open document between two checks of it, so that a keystroke is
//! parsed and segmented again only where it changed.
//!
//! Two things are kept, and each is told of every edit before the next check:
//! - the host's parse ([`orthra_hosts::parsed::Parsed`]), which tree-sitter reuses wherever the
//!   edits did not reach;
//! - the words of every span of the last check. Segmentation reads a span's text and the rules
//!   and nothing else, so a span that comes back at the same range, of the same kind, untouched by
//!   any edit since, has the same text and the same words. An edit drops every span it touches at
//!   its edges, and moves the ones after it. Inside a span, it drops the words of the lines it
//!   touches and moves the words after them: no word, and no pair of backticks, crosses a line, so
//!   a span's words are its lines' words, and only the lines an edit touched are segmented again.
//!   A page of plain text, or a long paragraph, is one span.
//!
//! Nothing kept changes an answer: `incremental == from-scratch` holds every fixture's edited
//! findings to a fresh check's.

use std::ops::Range;

use orthra_hosts::{Span, SpanKind};
use orthra_segment::{Rules, Word};
use orthra_text::{TextRange, TextSize, script::Script};

/// The rules a document's words were segmented under: its host, whether backslashes escape and
/// whether doubled ones do, and each word-internal character with its script.
type SegmentedBy = (&'static str, bool, bool, Vec<(char, Script)>);

/// What a check of a document kept for the next one. Empty until the first check.
#[derive(Debug, Default)]
pub struct Parsed {
    pub(crate) host: orthra_hosts::parsed::Parsed,
    words: KeptWords,
    /// The verdicts of the last check, each kept word's: see `verdicts.rs`.
    pub(crate) verdicts: crate::verdicts::KeptVerdicts,
}

impl Parsed {
    /// `range` of `before`, the text as it is now, is about to become `inserted`.
    pub fn edit(&mut self, before: &str, range: TextRange, inserted: &str) {
        self.host.edit(before, range, inserted);
        self.words.edit(range, TextSize::of(inserted));
    }

    /// The text is about to be replaced whole: nothing kept is worth keeping.
    pub fn clear(&mut self) {
        self.host.clear();
        self.words = KeptWords::default();
        self.verdicts = crate::verdicts::KeptVerdicts::default();
    }

    /// The words of `spans` and the kind of span each is in, segmented under `rules` by the host
    /// `host`: the kept words of every span the edits left alone, and the rest segmented now. With
    /// each word, its index among the words kept before, if it is one of them (`u32::MAX` if not):
    /// its index among the words kept now is its own.
    pub(crate) fn words(
        &mut self,
        text: &str,
        spans: &[Span],
        host: &'static str,
        rules: &Rules<'_>,
    ) -> (Vec<Word>, Vec<SpanKind>, Vec<u32>) {
        self.words.segment(text, spans, host, rules)
    }
}

#[derive(Debug, Default)]
struct KeptWords {
    /// The rules the words were segmented under: the host, its escapes, and the word-internal
    /// characters of the packs. Words segmented under other rules are not reused.
    rules: Option<SegmentedBy>,
    spans: Vec<KeptSpan>,
    /// Every kept span's words, each relative to its span's start.
    words: Vec<Word>,
}

#[derive(Debug)]
struct KeptSpan {
    range: TextRange,
    kind: SpanKind,
    words: Range<usize>,
    /// Where edits inside it wrote since, in the text as it is now: the lines there are segmented
    /// again, and its words there were dropped.
    dirty: Option<TextRange>,
}

impl KeptWords {
    fn edit(&mut self, range: TextRange, inserted: TextSize) {
        let (start, end) = (range.start(), range.end());
        let words = &mut self.words;
        self.spans.retain_mut(|kept| {
            if kept.range.end() < start {
                true
            } else if kept.range.start() > end {
                // After the edit: `kept.range.start() > end >= end - start`, so this cannot wrap.
                kept.range = TextRange::at(
                    kept.range.start() - (end - start) + inserted,
                    kept.range.len(),
                );
                if let Some(dirty) = &mut kept.dirty {
                    *dirty = TextRange::at(dirty.start() - (end - start) + inserted, dirty.len());
                }
                true
            } else if kept.range.start() < start && end < kept.range.end() {
                // Inside it: its words there go, and the ones after move.
                let base = kept.range.start();
                let (from, to) = (start - base, end - base);
                for word in &mut words[kept.words.clone()] {
                    if word.range.start() == DROPPED {
                        continue;
                    }
                    if word.range.start() >= to {
                        word.range = TextRange::at(
                            word.range.start() - (to - from) + inserted,
                            word.range.len(),
                        );
                        word.run = TextRange::at(
                            word.run.start() - (to - from) + inserted,
                            word.run.len(),
                        );
                    } else if word.run.end() >= from {
                        // Touched, or on the edit's line: segmented again with its line.
                        word.range = TextRange::empty(DROPPED);
                    }
                }
                kept.range = TextRange::new(base, kept.range.end() - (end - start) + inserted);
                let written = TextRange::at(start, inserted);
                kept.dirty = Some(match kept.dirty {
                    None => written,
                    Some(dirty) => {
                        // The old dirty range in the text as it is now: what is past the edit
                        // moves, and what the edit replaced is the edit's.
                        let moved = |at: TextSize| {
                            if at >= end {
                                at - (end - start) + inserted
                            } else {
                                at.min(start)
                            }
                        };
                        TextRange::new(
                            moved(dirty.start()).min(start),
                            moved(dirty.end()).max(start + inserted),
                        )
                    }
                });
                true
            } else {
                // Touched at its edges: text written at a span's end may be part of it.
                false
            }
        });
    }

    fn segment(
        &mut self,
        text: &str,
        spans: &[Span],
        host: &'static str,
        rules: &Rules<'_>,
    ) -> (Vec<Word>, Vec<SpanKind>, Vec<u32>) {
        let segmented_by = (
            host,
            rules.backslash_escapes,
            rules.doubled_escapes,
            rules.word_internal.to_vec(),
        );
        if self.rules.as_ref() != Some(&segmented_by) {
            self.spans.clear();
            self.words.clear();
            self.rules = Some(segmented_by);
        }
        // Spans and kept spans are both in order, so one walk pairs each span with its old self:
        // its words, and the lines an edit inside it touched, which are segmented again.
        let mut next = 0;
        let reused: Vec<Option<(Range<usize>, Option<TextRange>)>> = spans
            .iter()
            .map(|span| {
                while self
                    .spans
                    .get(next)
                    .is_some_and(|kept| kept.range.start() < span.range.start())
                {
                    next += 1;
                }
                self.spans
                    .get(next)
                    .filter(|kept| kept.range == span.range && kept.kind == span.kind)
                    .map(|kept| {
                        let lines = kept.dirty.map(|dirty| lines_of(text, span.range, dirty));
                        (kept.words.clone(), lines)
                    })
            })
            .collect();

        // Everything else in one call, as segmentation shares its buffers across a document.
        let mut fresh = Vec::new();
        orthra_segment::words(
            text,
            spans
                .iter()
                .zip(&reused)
                .filter_map(|(span, reused)| match reused {
                    None => Some(span.range),
                    Some((_, lines)) => *lines,
                }),
            rules,
            &mut fresh,
        );

        let mut words = Vec::with_capacity(fresh.len() + self.words.len());
        let mut places = Vec::with_capacity(words.capacity());
        let mut origins: Vec<u32> = Vec::with_capacity(words.capacity());
        let mut kept_spans = Vec::with_capacity(spans.len());
        let mut kept_words = Vec::with_capacity(words.capacity());
        let mut fresh = fresh.into_iter().peekable();
        for (span, reused) in spans.iter().zip(reused) {
            let first = words.len();
            let base = span.range.start();
            match reused {
                Some((old, None)) => {
                    origins.extend(old.clone().map(index));
                    words.extend(self.words[old].iter().map(|word| moved(word, base, true)));
                }
                Some((old, Some(lines))) => {
                    // The kept words before the lines the edits touched, those lines' words now,
                    // and the kept words after them.
                    let kept = old
                        .filter(|&at| self.words[at].range.start() != DROPPED)
                        .map(|at| (at, moved(&self.words[at], base, true)));
                    let mut after = Vec::new();
                    for (at, word) in kept {
                        if word.range.end() <= lines.start() {
                            origins.push(index(at));
                            words.push(word);
                        } else if word.range.start() >= lines.end() {
                            after.push((at, word));
                        }
                    }
                    while let Some(word) = fresh.next_if(|word| word.range.start() < lines.end()) {
                        origins.push(u32::MAX);
                        words.push(word);
                    }
                    for (at, word) in after {
                        origins.push(index(at));
                        words.push(word);
                    }
                }
                None => {
                    while let Some(word) =
                        fresh.next_if(|word| word.range.start() < span.range.end())
                    {
                        origins.push(u32::MAX);
                        words.push(word);
                    }
                }
            }
            places.extend(std::iter::repeat_n(span.kind, words.len() - first));
            let at = kept_words.len();
            kept_words.extend(words[first..].iter().map(|word| moved(word, base, false)));
            kept_spans.push(KeptSpan {
                range: span.range,
                kind: span.kind,
                words: at..kept_words.len(),
                dirty: None,
            });
        }
        self.spans = kept_spans;
        self.words = kept_words;
        (words, places, origins)
    }
}

/// A kept word's index, as a check records where its words came from.
fn index(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

/// Where a kept word an edit touched is put, to be dropped when its span is next segmented.
const DROPPED: TextSize = TextSize::new(u32::MAX);

/// The whole lines of `span` that `dirty` touches: from the start of the line it starts on to the
/// end of the line it ends on, within the span.
fn lines_of(text: &str, span: TextRange, dirty: TextRange) -> TextRange {
    let (from, to) = (usize::from(span.start()), usize::from(span.end()));
    let start = usize::from(dirty.start()).clamp(from, to);
    let end = usize::from(dirty.end()).clamp(start, to);
    let first = text[from..start]
        .rfind('\n')
        .map_or(from, |at| from + at + 1);
    let last = text[end..to].find('\n').map_or(to, |at| end + at);
    TextRange::new(
        TextSize::try_from(first).unwrap_or(span.start()),
        TextSize::try_from(last).unwrap_or(span.end()),
    )
}

/// `word` moved to start from `base` (`to`), or from the start of the text to `base` (`!to`).
fn moved(word: &Word, base: TextSize, to: bool) -> Word {
    let shift = |range: TextRange| {
        if to { range + base } else { range - base }
    };
    Word {
        range: shift(word.range),
        run: shift(word.run),
        ..*word
    }
}
