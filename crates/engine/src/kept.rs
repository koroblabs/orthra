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
    /// Which kept words were on a line naming people at the last check: see `named_lines.rs`.
    pub(crate) named: crate::named_lines::KeptNamed,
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
        self.named = crate::named_lines::KeptNamed::default();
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
    ) -> Segmented {
        self.words.segment(text, spans, host, rules)
    }
}

#[derive(Debug, Default)]
struct KeptWords {
    /// The rules the words were segmented under: the host, its escapes, and the word-internal
    /// characters of the packs. Words segmented under other rules are not reused.
    rules: Option<SegmentedBy>,
    spans: Vec<KeptSpan>,
    /// Every kept span's words, where they are in the text as it is now, in the spans' order, and
    /// the kind of span each is in. An edit moves the ones after it in one pass, and a check
    /// copies a run of untouched spans' words whole: rebuilt a span at a time, relative to each
    /// span, they cost phrost's `08-types.md`, 11 000 spans of 43 000 words, 1.1 ms a keystroke
    /// (2026-11-30).
    words: Vec<Word>,
    places: Vec<SpanKind>,
    /// What the edits since the last check wrote, in the text as it is now.
    touched: Option<TextRange>,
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
        // After the edit: `at > end >= end - start`, so this cannot wrap.
        let moved = |at: TextSize| at - (end - start) + inserted;
        let shift = |word: &mut Word| {
            if word.range.start() != DROPPED {
                word.range = TextRange::at(moved(word.range.start()), word.range.len());
                word.run = TextRange::at(moved(word.run.start()), word.run.len());
            }
        };
        let words = &mut self.words;
        // The words of the spans after the edit, which follow every other kept word.
        let mut after = None;
        self.spans.retain_mut(|kept| {
            if kept.range.end() < start {
                true
            } else if kept.range.start() > end {
                after.get_or_insert(kept.words.start);
                kept.range = TextRange::at(moved(kept.range.start()), kept.range.len());
                if let Some(dirty) = &mut kept.dirty {
                    *dirty = TextRange::at(moved(dirty.start()), dirty.len());
                }
                true
            } else if kept.range.start() < start && end < kept.range.end() {
                // Inside it: its words there go, and the ones after move.
                for word in &mut words[kept.words.clone()] {
                    if word.range.start() == DROPPED {
                        continue;
                    }
                    if word.range.start() >= end {
                        shift(word);
                    } else if word.run.end() >= start {
                        // Touched, or on the edit's line: segmented again with its line.
                        word.range = TextRange::empty(DROPPED);
                    }
                }
                kept.range = TextRange::new(kept.range.start(), moved(kept.range.end()));
                let written = TextRange::at(start, inserted);
                kept.dirty = Some(match kept.dirty {
                    None => written,
                    Some(dirty) => {
                        // The old dirty range in the text as it is now: what is past the edit
                        // moves, and what the edit replaced is the edit's.
                        let mapped = |at: TextSize| {
                            if at >= end {
                                at - (end - start) + inserted
                            } else {
                                at.min(start)
                            }
                        };
                        TextRange::new(
                            mapped(dirty.start()).min(start),
                            mapped(dirty.end()).max(start + inserted),
                        )
                    }
                });
                true
            } else {
                // Touched at its edges: text written at a span's end may be part of it.
                false
            }
        });
        if let Some(after) = after {
            words[after..].iter_mut().for_each(shift);
        }
        let written = TextRange::at(start, inserted);
        self.touched = Some(match self.touched {
            None => written,
            Some(touched) => {
                let mapped = |at: TextSize| if at >= end { moved(at) } else { at.min(start) };
                TextRange::new(
                    mapped(touched.start()).min(start),
                    mapped(touched.end()).max(start + inserted),
                )
            }
        });
    }

    fn segment(
        &mut self,
        text: &str,
        spans: &[Span],
        host: &'static str,
        rules: &Rules<'_>,
    ) -> Segmented {
        let segmented_by = (
            host,
            rules.backslash_escapes,
            rules.doubled_escapes,
            rules.word_internal.to_vec(),
        );
        if self.rules.as_ref() != Some(&segmented_by) {
            self.spans.clear();
            self.words.clear();
            self.places.clear();
            self.rules = Some(segmented_by);
        }
        // What changed: what the edits wrote, the spans that came back other than they were or
        // not at all, and the lines an edit inside a span touched.
        let mut changed = self.touched.take();
        let mut change = |range: TextRange| {
            changed = Some(changed.map_or(range, |changed| changed.cover(range)));
        };
        // Spans and kept spans are both in order, so one walk pairs each span with its old self:
        // its words, and the lines an edit inside it touched, which are segmented again.
        let mut next = 0;
        let reused: Vec<Option<(Range<usize>, Option<TextRange>)>> = spans
            .iter()
            .map(|span| {
                while let Some(kept) = self
                    .spans
                    .get(next)
                    .filter(|kept| kept.range.start() < span.range.start())
                {
                    change(kept.range);
                    next += 1;
                }
                let reused = self
                    .spans
                    .get(next)
                    .filter(|kept| kept.range == span.range && kept.kind == span.kind)
                    .map(|kept| {
                        let lines = kept.dirty.map(|dirty| lines_of(text, span.range, dirty));
                        (kept.words.clone(), lines)
                    });
                match &reused {
                    Some((_, None)) => next += 1,
                    Some((_, Some(lines))) => {
                        change(*lines);
                        next += 1;
                    }
                    None => change(span.range),
                }
                reused
            })
            .collect();
        for kept in self.spans.get(next..).unwrap_or_default() {
            change(kept.range);
        }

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

        let mut built = Built {
            words: Vec::with_capacity(fresh.len() + self.words.len()),
            places: Vec::with_capacity(fresh.len() + self.words.len()),
            origins: Vec::with_capacity(fresh.len() + self.words.len()),
            run: None,
        };
        let mut kept_spans = Vec::with_capacity(spans.len());
        let mut fresh = fresh.into_iter().peekable();
        for (span, reused) in spans.iter().zip(reused) {
            let first = built.len();
            match reused {
                Some((old, None)) => {
                    // Untouched: its words copied with its neighbors', as one run.
                    let len = old.len();
                    built.copy(old, &self.words, &self.places);
                    kept_spans.push(KeptSpan {
                        range: span.range,
                        kind: span.kind,
                        words: first..first + len,
                        dirty: None,
                    });
                    continue;
                }
                Some((old, Some(lines))) => {
                    built.flush(&self.words, &self.places);
                    // The kept words before the lines the edits touched, those lines' words now,
                    // and the kept words after them.
                    let mut after = Vec::new();
                    for at in old {
                        let word = self.words[at];
                        if word.range.start() == DROPPED {
                            continue;
                        }
                        if word.range.end() <= lines.start() {
                            built.push(word, span.kind, index(at));
                        } else if word.range.start() >= lines.end() {
                            after.push((at, word));
                        }
                    }
                    while let Some(word) = fresh.next_if(|word| word.range.start() < lines.end()) {
                        built.push(word, span.kind, u32::MAX);
                    }
                    for (at, word) in after {
                        built.push(word, span.kind, index(at));
                    }
                }
                None => {
                    built.flush(&self.words, &self.places);
                    while let Some(word) =
                        fresh.next_if(|word| word.range.start() < span.range.end())
                    {
                        built.push(word, span.kind, u32::MAX);
                    }
                }
            }
            kept_spans.push(KeptSpan {
                range: span.range,
                kind: span.kind,
                words: first..built.len(),
                dirty: None,
            });
        }
        built.flush(&self.words, &self.places);
        self.spans = kept_spans;
        self.words.clone_from(&built.words);
        self.places.clone_from(&built.places);
        Segmented {
            words: built.words,
            places: built.places,
            origins: built.origins,
            changed,
        }
    }
}

/// A check's words, segmented or kept: each with the kind of span it is in and its index among
/// the words kept before (`u32::MAX` if it was segmented now), and what changed since the last
/// check, in the text as it is now: a word outside it, and outside its lines, came back as it was.
pub(crate) struct Segmented {
    pub(crate) words: Vec<Word>,
    pub(crate) places: Vec<SpanKind>,
    pub(crate) origins: Vec<u32>,
    /// `None` when nothing did.
    pub(crate) changed: Option<TextRange>,
}

/// A check's words as they are built: what is pushed, and a run of kept words still to copy.
struct Built {
    words: Vec<Word>,
    places: Vec<SpanKind>,
    origins: Vec<u32>,
    run: Option<Range<usize>>,
}

impl Built {
    /// How many words are built, the run still to copy among them.
    fn len(&self) -> usize {
        self.words.len() + self.run.as_ref().map_or(0, ExactSizeIterator::len)
    }

    /// The kept words `old`, copied with the run before them when they follow it.
    fn copy(&mut self, old: Range<usize>, words: &[Word], places: &[SpanKind]) {
        match &mut self.run {
            Some(run) if run.end == old.start => run.end = old.end,
            _ => {
                self.flush(words, places);
                self.run = Some(old);
            }
        }
    }

    /// The run of kept words, copied.
    fn flush(&mut self, words: &[Word], places: &[SpanKind]) {
        if let Some(run) = self.run.take() {
            self.words.extend_from_slice(&words[run.clone()]);
            self.places.extend_from_slice(&places[run.clone()]);
            self.origins.extend(run.map(index));
        }
    }

    fn push(&mut self, word: Word, place: SpanKind, origin: u32) {
        self.words.push(word);
        self.places.push(place);
        self.origins.push(origin);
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
