//! An incremental scan: what a scan of a document keeps for the next one, so that a keystroke is
//! read again only around the edit and not from the start.
//!
//! The scanner's state is kept at points along the text, at the start of a line every
//! [`SPACING`] bytes or so. After edits, a scan resumes from the last point before the first of
//! them, with the tokens found before it, and reads on until, past the last edit, it reaches a line
//! the old scan kept a point at with the same state, its positions past the edits moved as the
//! text moved: from there it would find what the old scan found, moved by what the edits added,
//! and those tokens and points are taken as they were. Tokens before a point are final, as nothing
//! after a line's start changes what was found before it; tokens past the edits move with the
//! text, but for one the state held from before them, which stays where it is.
//!
//! A markup language, a stylesheet, TeX, reStructuredText, and a language with embeds, regions of
//! another language's it opens anywhere, are read whole every time. The text outside a language's
//! code, PHP's page, is read in one step and holds no point, so PHP keeps.

use orthra_text::{TextRange, TextSize};

use super::{Scanner, Suspended, Test};
use crate::{
    Languages, Token,
    declare::{Declarer, shifted},
    rules::Rules,
};

/// How far apart points are kept: a resumed scan reads about this much before an edit, and keeps
/// a state each time, a few hundred bytes. In tests, a few lines, so that a sample of a page has
/// points enough to resume from and to meet.
const SPACING: usize = if cfg!(test) { 32 } else { 1024 };

/// What a scan of a document kept for the next scan of it, and the edits told since.
#[derive(Default)]
pub struct Lexed<'r> {
    language: Option<usize>,
    /// The length of the text it was scanned from.
    len: usize,
    tokens: Vec<Token>,
    points: Vec<Point<'r>>,
    /// Where the edits since are: from `start`, the same in the old text and the new, to `end` in
    /// the new, and how much longer they made the text.
    dirty: Option<Dirty>,
    /// Whether the last scan met the scan before it, past the edits, and took the rest from it:
    /// what makes a keystroke cheap, which a test holds.
    met: bool,
}

impl std::fmt::Debug for Lexed<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lexed")
            .field("tokens", &self.tokens.len())
            .field("points", &self.points.len())
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy)]
struct Dirty {
    start: usize,
    end: usize,
    delta: i64,
}

impl Lexed<'_> {
    /// `range` of the text as it is now is about to become `inserted` bytes.
    pub fn edit(&mut self, range: TextRange, inserted: usize) {
        let (start, end) = (usize::from(range.start()), usize::from(range.end()));
        let change = inserted as i64 - (end - start) as i64;
        self.dirty = Some(match self.dirty {
            None => Dirty {
                start,
                end: start + inserted,
                delta: change,
            },
            Some(dirty) => {
                // Where the old dirty end is once this edit is made, then the edit's own end.
                let moved = if dirty.end <= start {
                    dirty.end
                } else if dirty.end >= end {
                    (dirty.end as i64 + change) as usize
                } else {
                    start + inserted
                };
                Dirty {
                    start: dirty.start.min(start),
                    end: moved.max(start + inserted),
                    delta: dirty.delta + change,
                }
            }
        });
    }

    /// Nothing kept is worth keeping: the text is replaced whole.
    pub fn clear(&mut self) {
        *self = Lexed::default();
    }

    /// Whether the last scan met the one before it and took the rest of the text from it.
    pub fn met(&self) -> bool {
        self.met
    }
}

#[derive(Clone)]
pub(crate) struct Point<'r> {
    at: usize,
    /// How far the scan had looked when it got here: a scan resumed from it reads again only
    /// edits from there on.
    reach: usize,
    /// How many tokens the scan had found when it got here.
    tokens: usize,
    state: State<'r>,
}

/// Everything the scanner reads on with, but the text.
#[derive(Clone, PartialEq)]
struct State<'r> {
    depth: u32,
    value_ended: bool,
    suspended: Vec<Suspended>,
    test: Option<Test>,
    skip_at: Option<usize>,
    key_at: bool,
    /// How far back the line began, which moves with the point.
    line_back: usize,
    flows: Vec<u8>,
    brackets: Vec<u8>,
    callers: Vec<u16>,
    run: Option<(usize, bool)>,
    declarer: Declarer<'r>,
}

impl State<'_> {
    fn shift(&mut self, from: usize, delta: i64) {
        let moved = |at: usize| {
            if at >= from {
                (at as i64 + delta) as usize
            } else {
                at
            }
        };
        if let Some(test) = &mut self.test {
            test.start = moved(test.start);
        }
        self.skip_at = self.skip_at.map(moved);
        self.run = self.run.map(|(at, doc)| (moved(at), doc));
        self.declarer.shift(to_size(from), delta);
    }
}

/// What a scan records as it goes: its points, and the old scan's, which it meets again.
pub(crate) struct Track<'r> {
    points: Vec<Point<'r>>,
    last: usize,
    old: Vec<Point<'r>>,
    /// Where the text is the old text again, moved by `delta`.
    from: usize,
    delta: i64,
    met: Option<usize>,
}

impl<'r> Scanner<'r, '_> {
    fn state(&self) -> State<'r> {
        State {
            depth: self.depth,
            value_ended: self.value_ended,
            suspended: self.suspended.clone(),
            test: self.test.clone(),
            skip_at: self.skip_at,
            key_at: self.key_at,
            line_back: self.line_back(),
            flows: self.flows.clone(),
            brackets: self.brackets.clone(),
            callers: self.callers.clone(),
            run: self.run,
            declarer: self.declarer.clone(),
        }
    }

    fn is(&self, state: &State<'r>) -> bool {
        self.depth == state.depth
            && self.value_ended == state.value_ended
            && self.suspended == state.suspended
            && self.test == state.test
            && self.skip_at == state.skip_at
            && self.key_at == state.key_at
            && self.line_back() == state.line_back
            && self.flows == state.flows
            && self.brackets == state.brackets
            && self.callers == state.callers
            && self.run == state.run
            && self.declarer == state.declarer
    }

    fn restore(&mut self, at: usize, state: State<'r>) {
        self.at = at;
        self.depth = state.depth;
        self.value_ended = state.value_ended;
        self.suspended = state.suspended;
        self.test = state.test;
        self.skip_at = state.skip_at;
        self.key_at = state.key_at;
        self.line_at = at - state.line_back;
        self.flows = state.flows;
        self.brackets = state.brackets;
        self.callers = state.callers;
        self.run = state.run;
        self.declarer = state.declarer;
    }

    /// How far back the line began, for a data format, whose keys it decides; nothing for any
    /// other, whose scanner does not follow lines, and whose state then holds no position.
    fn line_back(&self) -> usize {
        if self.rules.keys.is_some() {
            self.at - self.line_at
        } else {
            0
        }
    }

    /// At the start of a line: a point kept, if one is due; whether the scan met the old one here.
    pub(super) fn point(&mut self) -> bool {
        let at = self.at;
        let Some(track) = &self.track else {
            return false;
        };
        // A comment that the line here may go on with: its token is not done, and no scan
        // resumes or meets inside it.
        if self
            .run
            .is_some_and(|(until, _)| self.right_below(until, at))
        {
            return false;
        }
        if at >= track.from {
            let old = at as i64 - track.delta;
            // The old point's state, its positions past the edits moved as the text moved: what
            // the scan holds here if it reads on as the old one did.
            let moved = |point: &Point<'r>| {
                let mut state = point.state.clone();
                state.shift((track.from as i64 - track.delta) as usize, track.delta);
                state
            };
            if let Ok(old) = usize::try_from(old)
                && let Ok(i) = track.old.binary_search_by_key(&old, |point| point.at)
                && self.is(&moved(&track.old[i]))
            {
                if let Some(track) = &mut self.track {
                    track.met = Some(i);
                }
                return true;
            }
        }
        if at >= track.last + SPACING {
            let point = Point {
                at,
                reach: self.reach.get().max(at),
                tokens: self.out.len(),
                state: self.state(),
            };
            if let Some(track) = &mut self.track {
                track.points.push(point);
                track.last = at;
            }
        }
        false
    }
}

impl Languages {
    /// Everything the language at `index` finds in `text`, as [`Languages::scan`] finds it, read
    /// again only around the edits `lexed` was told of since it last scanned the document.
    pub fn scan_kept<'r>(
        &'r self,
        text: &str,
        index: usize,
        lexed: &mut Lexed<'r>,
        out: &mut Vec<Token>,
    ) {
        let Ok(rules) = self.rules(index) else {
            return;
        };
        if !rules.keeps() {
            lexed.clear();
            self.scan(text, index, out);
            return;
        }
        let language = u16::try_from(index).unwrap_or(u16::MAX);
        let fits = lexed.language == Some(index)
            && !lexed.points.is_empty()
            && lexed.len as i64 + lexed.dirty.map_or(0, |dirty| dirty.delta) == text.len() as i64;
        let from = out.len();
        let mut scanner = Scanner::new(text, rules, Some(self), language, out);
        match lexed.dirty.take().filter(|_| fits) {
            Some(dirty) => {
                // The last point whose scan had not looked at the edits yet.
                let resume = lexed
                    .points
                    .partition_point(|point| point.reach <= dirty.start)
                    .saturating_sub(1);
                let point = lexed.points[resume].clone();
                scanner.out.extend_from_slice(&lexed.tokens[..point.tokens]);
                scanner.track = Some(Track {
                    points: lexed.points[..=resume].to_vec(),
                    last: point.at,
                    old: std::mem::take(&mut lexed.points),
                    from: dirty.end,
                    delta: dirty.delta,
                    met: None,
                });
                scanner.reach.set(point.reach);
                scanner.restore(point.at, point.state);
            }
            None if fits => {
                scanner.out.extend_from_slice(&lexed.tokens);
                return;
            }
            None => {
                let point = Point {
                    at: 0,
                    reach: 0,
                    tokens: 0,
                    state: scanner.state(),
                };
                scanner.track = Some(Track {
                    points: vec![point],
                    last: 0,
                    old: Vec::new(),
                    from: usize::MAX,
                    delta: 0,
                    met: None,
                });
            }
        }
        let Some(mut track) = scanner.run_kept() else {
            return;
        };
        if let Some(i) = track.met {
            // From here the old scan's tokens and points, moved with the text.
            // Past the edits, the old scan's tokens and positions move with the text, as the
            // state the scan met them by did; a token the state held from before them stays.
            let met = &track.old[i];
            let delta = track.delta;
            let old_from = (track.from as i64 - delta) as usize;
            let found = out.len() - from;
            out.extend(lexed.tokens[met.tokens..].iter().map(|token| Token {
                range: shifted(token.range, to_size(old_from), delta),
                ..*token
            }));
            let base = met.tokens;
            for mut point in track.old.drain(i..) {
                point.state.shift(old_from, delta);
                point.at = (point.at as i64 + delta) as usize;
                point.reach = (point.reach as i64 + delta) as usize;
                point.tokens = found + (point.tokens - base);
                track.points.push(point);
            }
        }
        lexed.met = track.met.is_some();
        lexed.language = Some(index);
        lexed.len = text.len();
        lexed.tokens.clear();
        lexed.tokens.extend_from_slice(&out[from..]);
        lexed.points = track.points;
    }
}

impl Rules {
    /// Whether a scan of this language can be resumed from a point: one that opens no embed, and
    /// is no markup.
    fn keeps(&self) -> bool {
        self.markup.is_none()
            && self.tex.is_none()
            && self.rst.is_none()
            && self.css.is_none()
            && self.embeds.is_empty()
    }
}

fn to_size(at: usize) -> TextSize {
    TextSize::try_from(at).unwrap_or(TextSize::new(u32::MAX))
}
