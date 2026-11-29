//! Comment lines, and lines of prose such as a `LICENSE`'s, that name people: `# Author: Jens Getreu <getreu at web.de>`. A license header or
//! a theme's credits is a list of names, and on helix's TOML such lines were 121 of 262 findings.
//! Which labels say so is each pack's data (`name-labels`, and `name-lines` for a word that needs no
//! colon, `Copyright`), because `Author` is English. A line of a few words and an email in angle
//! brackets is a name whatever the language: ` *  arcizan <ghostrevery@gmail.com>`. On redis,
//! copyright lines' names were a fifth of what was reported (2026-11-08).
//!
//! A handle in a code comment's conventions is a name too: `TODO(nweiz)`, and the code review
//! comments of OCaml's shops, `CR rgrinberg:` and `CR-someday amokhov:`. On dune they were 114 of
//! 347 findings, and `TODO(username)` is Dart's and Go's style (2026-11-09).

use std::borrow::Cow;

use orthra_hosts::SpanKind;
use orthra_segment::Word;
use rustc_hash::FxHashSet;

#[cfg(test)]
mod tests;

/// Which of an open document's kept words were on a line naming people at its last check, and the
/// engine's stamp then: a word whose line no edit reached since, read under the same labels, is
/// on one still.
#[derive(Debug, Default)]
pub(crate) struct KeptNamed {
    pub(crate) stamp: u64,
    /// One per kept word, or none when no word was.
    pub(crate) flags: Vec<bool>,
}

/// `items` without the ones `dropped` flags, one flag per item, or none.
pub(crate) fn drop_flagged<T>(dropped: &[bool], items: &mut Vec<T>) {
    if dropped.contains(&true) {
        let mut flags = dropped.iter();
        items.retain(|_| !flags.next().is_some_and(|dropped| *dropped));
    }
}

/// The labels every enabled pack gives, lower-cased: `author`, `original author`.
#[derive(Debug, Clone, Default)]
pub(crate) struct NameLabels {
    labels: Vec<Box<str>>,
    /// Words that start a line of names without a colon: `copyright`, `created by`.
    lines: Vec<Box<str>>,
    /// The first word of each label: a line can only be labeled if its first word is one.
    firsts: FxHashSet<Box<str>>,
    /// The first word of each of `lines`, and those of one word: a line's first word is looked up
    /// once in each, where comparing it with every label of every pack cost 0.58 ms a check of a
    /// file of six thousand comment words (2026-11-29).
    line_firsts: FxHashSet<Box<str>>,
    notices: FxHashSet<Box<str>>,
}

impl NameLabels {
    pub(crate) fn new(labels: Vec<Box<str>>, lines: Vec<Box<str>>) -> NameLabels {
        let first = |entry: &str| entry.split(' ').next().map(Box::from);
        NameLabels {
            firsts: labels.iter().filter_map(|label| first(label)).collect(),
            line_firsts: lines.iter().filter_map(|line| first(line)).collect(),
            notices: lines
                .iter()
                .filter(|line| !line.contains(' '))
                .cloned()
                .collect(),
            labels,
            lines,
        }
    }

    /// Whether `word`, lower-cased as the labels are, a letter at a time, is in `set`: an ASCII
    /// word of up to 32 bytes is lowered on the stack.
    fn holds(set: &FxHashSet<Box<str>>, word: &str) -> bool {
        if word.len() <= 32 && word.is_ascii() {
            let mut lowered = [0u8; 32];
            let lowered = &mut lowered[..word.len()];
            lowered.copy_from_slice(word.as_bytes());
            lowered.make_ascii_lowercase();
            return std::str::from_utf8(lowered).is_ok_and(|lowered| set.contains(lowered));
        }
        let lowered: Cow<'_, str> = Cow::Owned(word.chars().flat_map(char::to_lowercase).collect());
        set.contains(&*lowered)
    }

    /// Drops the words of every comment line that names people: one that starts with a label and a
    /// colon, or a line word, or that is a few words and an email. The walk reads the text between
    /// words once, so it costs nothing per word beyond a look at that gap, and a line is read only
    /// from its first word.
    /// Which words it dropped, by their place before: empty when it dropped none.
    pub(crate) fn drop_named_lines(
        &self,
        text: &str,
        words: &mut Vec<Word>,
        places: &mut Vec<SpanKind>,
    ) -> Vec<bool> {
        // Empty until a word is dropped, which most documents never do.
        let mut dropped: Vec<bool> = Vec::new();
        self.mark(text, words, places, 0..words.len(), &mut dropped);
        drop_flagged(&dropped, words);
        drop_flagged(&dropped, places);
        dropped
    }

    /// Marks in `dropped`, one flag per word or none until one is marked, which of the words of
    /// `range` are on a line naming people, and unmarks the rest. `range` begins at a line's first
    /// word and ends at a line's last: what a line names is read from the line alone.
    pub(crate) fn mark(
        &self,
        text: &str,
        words: &[Word],
        places: &[SpanKind],
        range: std::ops::Range<usize>,
        dropped: &mut Vec<bool>,
    ) {
        let mut previous_end = range
            .start
            .checked_sub(1)
            .map_or(0, |i| usize::from(words[i].range.end()));
        // Words that start before this offset are on a named line.
        let mut named_until = 0;
        for i in range {
            let (word, place) = (&words[i], &places[i]);
            let start = usize::from(word.range.start());
            let gap = &text[previous_end..start];
            previous_end = usize::from(word.range.end());
            if start < named_until {
                dropped.resize(words.len(), false);
                dropped[i] = true;
                continue;
            }
            // The line so far, if the gap holds its start: most gaps are a space, and are read
            // past by a loop, where `rfind` cost phrost's 43 000-word `08-types.md` 1.5 ms a
            // check (2026-11-30).
            let head = match gap.as_bytes().iter().rposition(|b| *b == b'\n') {
                Some(at) => Some(&gap[at..]),
                None if i == 0 => Some(gap),
                None => None,
            };
            let named = matches!(place, SpanKind::Comment | SpanKind::DocComment)
                && Self::is_handle(text, words, i, gap)
                || matches!(
                    place,
                    SpanKind::Comment | SpanKind::DocComment | SpanKind::Prose
                ) && self.is_notice(&text[word.range])
                    && {
                        named_until = text[start..].find('\n').map_or(text.len(), |at| start + at);
                        true
                    }
                || matches!(
                    place,
                    SpanKind::Comment | SpanKind::DocComment | SpanKind::Prose
                ) && head.is_some_and(|head| {
                    Self::first_on_line(head) || Self::after_copyright_sign(head)
                }) && {
                    let line_end = text[start..].find('\n').map_or(text.len(), |at| start + at);
                    let line = &text[start..line_end];
                    let first = &text[word.range];
                    let names = head.is_some_and(Self::after_copyright_sign)
                        || self.begins_a_label(first) && self.labeled(line)
                        || self.begins_a_name_line(first, line)
                        || Self::name_and_email(line);
                    if names {
                        named_until = line_end;
                    }
                    names
                };
            if named {
                dropped.resize(words.len(), false);
                dropped[i] = true;
            } else if let Some(flag) = dropped.get_mut(i) {
                *flag = false;
            }
        }
    }

    /// Whether `word` is the first word of a label, ignoring case.
    fn begins_a_label(&self, word: &str) -> bool {
        Self::holds(&self.firsts, word)
    }

    /// Whether `word` is `lowered`, ignoring its case.
    fn same(word: &str, lowered: &str) -> bool {
        word.chars()
            .flat_map(char::to_lowercase)
            .eq(lowered.chars())
    }

    /// Whether `word` is a one-word name line written with its capital, `Copyright` or
    /// `COPYRIGHT`, which starts its holders' names wherever it is in a line: `<!-- Original image
    /// Copyright Dave Gandy -->`. A sentence about copyright writes it in lower case.
    fn is_notice(&self, word: &str) -> bool {
        word.starts_with(char::is_uppercase) && Self::holds(&self.notices, word)
    }

    /// Whether `line`, whose first word is `first`, starts with the words of a name line:
    /// `Copyright (c) 2009`, `Created by Olivier Poitrey on 9/21/09.` The first word is the
    /// segmenter's, so a colon or a bracket after it does not matter; the rest are read word by
    /// word.
    fn begins_a_name_line(&self, first: &str, line: &str) -> bool {
        if !Self::holds(&self.line_firsts, first) {
            return false;
        }
        self.lines.iter().any(|entry| {
            let mut wanted = entry.split(' ');
            let mut written = line.split_whitespace().skip(1);
            wanted.next().is_some_and(|word| Self::same(first, word))
                && wanted.all(|word| written.next().is_some_and(|w| Self::same(w, word)))
        })
    }

    /// Whether word `i`, after `gap`, the text since the word before it, is a handle: `nweiz` in
    /// `TODO(nweiz)`, `rgrinberg` in `CR rgrinberg:` and `amokhov` in `CR-someday amokhov:`. The
    /// markers are acronyms, which the segmenter makes no word of, so they are read in the gap.
    fn is_handle(text: &str, words: &[Word], i: usize, gap: &str) -> bool {
        const MARKERS: &[&str] = &["TODO", "FIXME", "XXX", "HACK", "NOTE", "BUG"];
        const REVIEWS: &[&str] = &["CR", "XCR"];
        // Whether `before` ends with one of `marks`, as a whole word.
        let ends_with = |before: &str, marks: &[&str]| {
            marks.iter().any(|mark| {
                before.strip_suffix(mark).is_some_and(|head| {
                    head.chars()
                        .next_back()
                        .is_none_or(|c| !c.is_alphanumeric())
                })
            })
        };
        let after = &text[usize::from(words[i].range.end())..];
        if let Some(before) = gap.strip_suffix('(') {
            return ends_with(before, MARKERS) && after.starts_with(')');
        }
        if !after.starts_with(':') {
            return false;
        }
        if gap
            .strip_suffix(' ')
            .is_some_and(|before| ends_with(before, REVIEWS))
        {
            return true;
        }
        // `CR-someday amokhov:`: the word before is the review's kind, after `CR-`.
        gap == " " && i > 0 && {
            let kind_start = usize::from(words[i - 1].range.start());
            let since = i
                .checked_sub(2)
                .map_or(0, |at| usize::from(words[at].range.end()));
            text[since..kind_start]
                .strip_suffix('-')
                .is_some_and(|before| ends_with(before, REVIEWS))
        }
    }

    /// Whether the line so far, `head`, is markers and a copyright sign, `(c)` or `©`, which says
    /// what follows is the holders' names in every language: ` * (c) Olivier Poitrey
    /// <rs@dailymotion.com>`.
    fn after_copyright_sign(head: &str) -> bool {
        // Read in place, as it is asked of every line's first word: a sign, and nothing else
        // alphanumeric around the signs.
        if !head.contains(['(', '©']) {
            return false;
        }
        let (mut rest, mut signed) = (head, false);
        while let Some(c) = rest.chars().next() {
            if let Some(after) = ["(c)", "(C)", "©"]
                .iter()
                .find_map(|sign| rest.strip_prefix(sign))
            {
                signed = true;
                rest = after;
            } else if c.is_alphanumeric() {
                return false;
            } else {
                rest = &rest[c.len_utf8()..];
            }
        }
        signed
    }

    /// Whether `line`, from its first word on, is one to four words of a name and an email in
    /// angle brackets, and no word after it: `Jane Doe <jane@example.com>`,
    /// `antirez <antirez at gmail dot com>`. A sentence that goes on past an email is prose.
    fn name_and_email(line: &str) -> bool {
        let Some(open) = line.find('<') else {
            return false;
        };
        let Some(close) = line[open..].find('>') else {
            return false;
        };
        let (name, email) = (&line[..open], &line[open + 1..open + close]);
        let after = &line[open + close + 1..];
        (email.contains('@') || email.contains(" at "))
            && !after.chars().any(char::is_alphabetic)
            && (1..=4).contains(&name.split_whitespace().count())
            && name
                .chars()
                .all(|c| c.is_alphabetic() || c.is_whitespace() || ".-'".contains(c))
    }

    /// Whether a word is the first on its line, given the line so far, `head`: nothing but
    /// markers, `#`, `//` or ` * `, since the line began.
    fn first_on_line(head: &str) -> bool {
        !head.chars().any(char::is_alphanumeric)
    }

    /// Whether `line` starts with a label, then a colon: `Author:`, `Original author :`.
    fn labeled(&self, line: &str) -> bool {
        let Some((lead, _)) = line.split_once(':') else {
            return false;
        };
        if !lead
            .chars()
            .all(|c| c.is_alphabetic() || c == '-' || c == ' ')
        {
            return false;
        }
        self.labels.iter().any(|label| {
            let mut written = lead.split_whitespace();
            label.split(' ').all(|part| {
                written
                    .next()
                    .is_some_and(|w| w.chars().flat_map(char::to_lowercase).eq(part.chars()))
            }) && written.next().is_none()
        })
    }
}
