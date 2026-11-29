//! A word: a name, a keyword that begins a rule, or a skip rule's, whose arguments are read past.

use super::{Scanner, is_word_start};
use crate::Kind;

impl Scanner<'_, '_> {
    pub(super) fn word(&mut self) {
        let start = self.at;
        let end = self.word_end(start);
        self.at = end;
        // A lifetime or a label, `'static`, is no keyword.
        if self.text[..start].ends_with('\'') && !self.rules.chars.is_empty() {
            return;
        }
        let word = &self.text[start..end];
        let rules = self.rules;
        let known = rules.words.get(word);
        self.value_ended = !known.is_some_and(|known| known.operator);
        if let Some(rule) = known
            .and_then(|known| known.skip_rule)
            .or(rules.any_skip)
            .map(|index| &rules.skips[index])
            // `import.meta`, `info.import`, `{ import: 102 }`: an object's, and no keyword; and
            // `pragma(env)` is no `#pragma`.
            .filter(|rule| {
                // An annotation's name goes on through its `.`: `@Parameterized.Parameters`.
                // A symbol is no keyword either: Ruby's `receive(:load)`.
                (&*rule.word == "*"
                    || !(self.text[end..].starts_with(['.', ':'])
                        || self.text[..start].ends_with('.')
                        || (self.text[..start].ends_with(':')
                            && !self.text[..start].ends_with("::"))))
                    && !rule.not.iter().any(|not| {
                        self.text[end..]
                            .trim_start_matches([' ', '\t'])
                            .starts_with(&**not)
                    })
                    && rule.after.as_deref().is_none_or(|after| {
                        self.text[..start]
                            .trim_end_matches([' ', '\t'])
                            .ends_with(after)
                    })
            })
        {
            // Any word's rule, an annotation's: the word is read as one, once, and its
            // arguments skipped.
            if &*rule.word == "*" {
                self.declarer.read_past_next();
                self.declarer.word(
                    self.range(start, end),
                    word,
                    false,
                    self.depth,
                    false,
                    false,
                    self.out,
                );
                // `@Parameterized.Parameters(...)`: the name's path is the annotation's too.
                let mut end = end;
                while self.text[end..].starts_with('.')
                    && self.text[end + 1..].starts_with(is_word_start)
                {
                    end = self.word_end(end + 1);
                }
                self.at = end;
                let at = end
                    + self.text[end..]
                        .bytes()
                        .take_while(|byte| matches!(byte, b' ' | b'\t'))
                        .count();
                if let Some(open) = rule.args.filter(|open| self.text[at..].starts_with(*open)) {
                    let close = match open {
                        '(' => ')',
                        '[' => ']',
                        _ => '}',
                    };
                    let skipped = self.balanced(at + open.len_utf8(), open, close);
                    self.push(at, skipped, Kind::Skip);
                    self.at = skipped;
                    self.value_ended = true;
                }
                return;
            }
            let mut at = end;
            at += self.text[at..]
                .chars()
                .take_while(|c| c.is_whitespace() || *c == '!')
                .map(char::len_utf8)
                .sum::<usize>();
            let opened = rule.args.filter(|open| self.text[at..].starts_with(*open));
            if rule.string {
                // The string right after the word or its bracket, `require("./path")`, read as
                // the word goes on being read.
                let from = match (rule.args, opened) {
                    (None, _) => Some(at),
                    (Some(_), Some(open)) => Some(
                        at + open.len_utf8()
                            + self.text[at + open.len_utf8()..]
                                .bytes()
                                .take_while(u8::is_ascii_whitespace)
                                .count(),
                    ),
                    (Some(_), None) => None,
                };
                if let Some(from) = from
                    && self.plain_string_at(from)
                {
                    self.skip_at = Some(from);
                    // The word names a path, and nothing: `export type * from "./types"`.
                    if rule.args.is_none() {
                        return;
                    }
                }
            } else if let Some(open) = opened {
                let close = match open {
                    '(' => ')',
                    '[' => ']',
                    _ => '}',
                };
                let skipped = self.balanced(at + open.len_utf8(), open, close);
                self.push(at, skipped, Kind::Skip);
                self.at = skipped;
                self.value_ended = true;
                return;
            }
            if opened.is_none()
                && let Some(until) = rule.until
            {
                let to = self.skip_end(end, until, rule.line);
                self.push(end, to, Kind::Skip);
                self.at = to;
                return;
            }
        }
        // A modifier is one only before a word: `get size()`, and not `get(key)`.
        let modifies = known.is_some_and(|known| known.skip)
            && self.text[end..]
                .trim_start_matches([' ', '\t'])
                .starts_with(is_word_start);
        // `from . import`: a word spaced from a `.` is no member's.
        let spaced = start > 0 && self.bytes[start - 1].is_ascii_whitespace();
        self.declarer.word(
            self.range(start, end),
            word,
            false,
            self.depth,
            modifies,
            spaced,
            self.out,
        );
    }

    /// Where a skip from `from` up to `until` ends: there, or at the language's close, or, for a
    /// skip of one line, at the end of the line or a bracket closing outside brackets.
    pub(super) fn skip_end(&self, from: usize, until: char, line: bool) -> usize {
        if line && until == '\n' {
            return self.skipped_line_end(from);
        }
        let stop = self.rules.outside.as_ref().map(|rule| &*rule.close);
        let rest = &self.text[from..];
        // A line a `\\` continues goes on: `#pragma message ("... \\` and the next.
        let mut found = rest.find(until);
        while until == '\n'
            && let Some(at) = found
            && rest[..at].trim_end_matches('\r').ends_with('\\')
        {
            found = rest[at + 1..].find(until).map(|next| at + 1 + next);
        }
        // A comment ends it too: `#include <string.h> /* memset */`.
        let to = found
            .into_iter()
            .chain(stop.and_then(|stop| rest.find(stop)))
            .chain(
                self.rules
                    .comments
                    .iter()
                    .filter_map(|rule| rest.find(&*rule.open)),
            )
            .min()
            .map_or(self.bytes.len(), |i| from + i);
        if line {
            let mut depth = 0i32;
            for (i, byte) in self.bytes[from..to].iter().enumerate() {
                match byte {
                    b'(' | b'[' | b'{' => depth += 1,
                    b')' | b']' | b'}' => {
                        depth -= 1;
                        if depth < 0 {
                            return from + i;
                        }
                    }
                    b'\n'
                        if depth == 0
                            && !self.text[from..from + i]
                                .trim_end_matches('\r')
                                .ends_with('\\') =>
                    {
                        return from + i;
                    }
                    _ => {}
                }
            }
        }
        to
    }

    /// Where a skip of one line from `from` ends: at the end of the line outside brackets, a
    /// bracket that closes outside them, or a comment; a quoted string read past whole, so that
    /// its `#`, `require "#{name}"`, opens no comment, and its brackets are none.
    pub(super) fn skipped_line_end(&self, from: usize) -> usize {
        let stop = self.rules.outside.as_ref().map(|rule| &*rule.close);
        let mut depth = 0i32;
        let mut at = from;
        while let Some(&byte) = self.bytes.get(at) {
            match byte {
                b'"' | b'\'' => {
                    let mut end = at + 1;
                    while let Some(&inner) = self.bytes.get(end) {
                        match inner {
                            b'\\' => end += 2,
                            b'\n' => break,
                            _ if inner == byte => break,
                            _ => end += 1,
                        }
                    }
                    // Past its close, or to the line's end that leaves it open.
                    at = if self.bytes.get(end) == Some(&byte) {
                        end + 1
                    } else {
                        end.min(self.bytes.len())
                    };
                    continue;
                }
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    depth -= 1;
                    if depth < 0 {
                        return at;
                    }
                }
                b'\n'
                    if depth == 0
                        && !self.bytes[from..at]
                            .strip_suffix(b"\r")
                            .unwrap_or(&self.bytes[from..at])
                            .ends_with(b"\\") =>
                {
                    return at;
                }
                _ => {}
            }
            let rest = &self.bytes[at..];
            if stop.is_some_and(|stop| rest.starts_with(stop.as_bytes()))
                || self
                    .rules
                    .comments
                    .iter()
                    .any(|rule| rest.starts_with(rule.open.as_bytes()))
            {
                return at;
            }
            at += 1;
        }
        self.bytes.len()
    }
}
