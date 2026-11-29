//! The text of strings and heredocs, and character literals: where a string ends, cut around its
//! escapes and interpolations.

use super::{Resume, Scanner, Suspended, is_word, is_word_start, to_size};
use crate::{
    Kind,
    rules::{Interpolation, StringRule},
};

/// An interpolation found in a string.
enum Interpolated {
    /// A variable, `$name`, to here.
    Variable(usize),
    /// Code, which starts this far in, up to this bracket.
    Code { from: usize, close: char },
    /// What looks like one and is the text's: a doubled `{{`, to here.
    Text(usize),
}

impl Scanner<'_, '_> {
    pub(super) fn string(&mut self) -> bool {
        let rules = self.rules;
        for (opener, index, _) in &rules.openers {
            if !self.bytes[self.at..].starts_with(opener.as_bytes()) {
                continue;
            }
            // A prefix or a raw string's `r` opens one only at the start of a word.
            if opener.starts_with(is_word) && self.after_word(self.at) {
                continue;
            }
            let rule = &rules.strings[*index];
            let mut content = self.at + opener.len();
            let raw_close;
            let close: &str = match rule.raw {
                Some((repeat, quote)) => {
                    let hashes = self.text[content..]
                        .chars()
                        .take_while(|c| *c == repeat)
                        .count();
                    let after = content + hashes * repeat.len_utf8();
                    if !self.text[after..].starts_with(quote) {
                        continue;
                    }
                    content = after + quote.len_utf8();
                    let mut close = quote.to_string();
                    close.extend(std::iter::repeat_n(repeat, hashes));
                    raw_close = close;
                    &raw_close
                }
                None => &rule.close,
            };
            let start = self.at;
            // A path a skip rule names: `from "./path"`.
            let skipped = self.skip_at == Some(start) || self.declarer.skips_strings(self.depth);
            // A docstring, if it is all its statement holds.
            let doc = !skipped && self.declarer.doc_due();
            if skipped {
                self.skip_at = None;
            } else {
                self.declarer.value(self.depth, self.out);
            }
            // A string uncut is one span, unless it interpolates: then one between its
            // interpolations, its escapes in it.
            if (rule.whole || (!rule.cut && rule.interpolate.is_empty())) && !skipped {
                let end = self.string_end(rule, content, close);
                let to = if self.bytes[..end].ends_with(close.as_bytes())
                    && end >= content + close.len()
                {
                    end - close.len()
                } else {
                    end
                };
                let kind = if doc && self.ends_statement(end) {
                    Kind::Doc
                } else if self.declarer.in_directive() {
                    // `#define AUTHORS "R. Ierusalimschy"`: a directive's string is a value.
                    Kind::Value
                } else {
                    rule.kind()
                };
                if rule.whole {
                    self.push(start, end, kind);
                } else {
                    self.push(content, to, kind);
                }
                self.at = end;
                self.value_ended = true;
                return true;
            }
            let (found, suspended) = (self.out.len(), self.suspended.len());
            let directive = self.declarer.in_directive();
            self.at = self.content(*index, content, close);
            // `#define PATH "/usr/" "lib"`: a directive's string is a value.
            if directive {
                for token in &mut self.out[found..] {
                    if token.kind == Kind::String {
                        token.kind = Kind::Value;
                    }
                }
            }
            // A doc read whole, its interpolations none.
            if doc && self.suspended.len() == suspended && self.ends_statement(self.at) {
                for token in &mut self.out[found..] {
                    token.kind = Kind::Doc;
                }
            }
            if rule.skip || skipped {
                let from = to_size(self.base + start);
                self.out
                    .retain(|token| !(token.kind == Kind::String && token.range.start() >= from));
                self.push(start, self.at, Kind::Skip);
            }
            return true;
        }
        false
    }

    /// Whether nothing but a comment follows `at` on its line, or a `;`: a string there is all its
    /// statement holds.
    fn ends_statement(&self, at: usize) -> bool {
        let rest = &self.text[at..];
        let rest = rest.trim_start_matches([' ', '\t']);
        rest.is_empty()
            || rest.starts_with(['\n', '\r', ';'])
            || self
                .rules
                .comments
                .iter()
                .any(|rule| rest.starts_with(&*rule.open))
    }

    /// The text of the string of rule `index` from `from` to its `close`, cut around escapes and
    /// interpolations; where the scan goes on: after the close, or where the code of an
    /// interpolation starts, read as code until its bracket closes and the string resumes here
    /// ([`Resume::String`]). Only the bytes that can start one of those are looked at: the rest is
    /// passed by `memchr`.
    pub(super) fn content(&mut self, index: usize, from: usize, close: &str) -> usize {
        let rules = self.rules;
        let rule = &rules.strings[index];
        let kind = rule.kind();
        let raw = rule.raw.is_some();
        let mut piece = from;
        let mut at = from;
        while at < self.bytes.len() {
            let Some(next) = self.next_stop(at, &rule.stops) else {
                break;
            };
            at = next;
            if self.bytes[at..].starts_with(close.as_bytes()) {
                if rule.doubled && self.bytes[at + close.len()..].starts_with(close.as_bytes()) {
                    at += 2 * close.len();
                    continue;
                }
                self.push(piece, at, kind);
                self.value_ended = true;
                return at + close.len();
            }
            if !raw && let Some(found) = self.interpolated(at, &rule.interpolate) {
                match found {
                    Interpolated::Text(end) => at = end,
                    Interpolated::Variable(end) => {
                        self.push(piece, at, kind);
                        at = end;
                        piece = at;
                    }
                    Interpolated::Code { from, close } => {
                        self.push(piece, at, kind);
                        self.suspended.push(Suspended {
                            depth: self.depth,
                            brackets: self.brackets.len(),
                            close,
                            resume: Resume::String(index),
                        });
                        self.depth += 1;
                        self.value_ended = false;
                        return at + from;
                    }
                }
                continue;
            }
            let c = self.char_at(at);
            if !raw && Some(c) == rule.escape {
                if !self.is_escape(at, &rule.escapes) {
                    // A backslash and what follows, as written: `'\\d+'` in PHP.
                    at += c.len_utf8();
                    continue;
                }
                if !rule.cut {
                    at = self.escape_end(at);
                    continue;
                }
                self.push(piece, at, kind);
                at = self.escape_end(at);
                piece = at;
                continue;
            }
            at += c.len_utf8();
        }
        self.push(piece, self.bytes.len(), kind);
        self.bytes.len()
    }

    /// Where a string read whole, from `from`, ends after its `close`: past its escapes, its
    /// doubled closes and the code of its interpolations.
    pub(super) fn string_end(&self, rule: &StringRule, from: usize, close: &str) -> usize {
        let raw = rule.raw.is_some();
        let mut at = from;
        while let Some(next) = self.next_stop(at, &rule.stops) {
            at = next;
            if self.bytes[at..].starts_with(close.as_bytes()) {
                if rule.doubled && self.bytes[at + close.len()..].starts_with(close.as_bytes()) {
                    at += 2 * close.len();
                    continue;
                }
                return at + close.len();
            }
            if !raw && let Some(end) = self.interpolation(at, &rule.interpolate) {
                at = end;
                continue;
            }
            let c = self.char_at(at);
            at = if !raw && Some(c) == rule.escape && self.is_escape(at, &rule.escapes) {
                self.escape_end(at)
            } else {
                at + c.len_utf8()
            };
        }
        self.bytes.len()
    }

    /// The next of `stops` at or after `at`.
    pub(super) fn next_stop(&self, at: usize, stops: &[u8]) -> Option<usize> {
        let rest = &self.bytes[at..];
        let found = match *stops {
            [] => None,
            [a] => memchr::memchr(a, rest),
            [a, b] => memchr::memchr2(a, b, rest),
            [a, b, c] => memchr::memchr3(a, b, c, rest),
            _ => rest.iter().position(|byte| stops.contains(byte)),
        };
        found.map(|i| at + i)
    }

    /// Whether the escape character at `at` makes an escape: what follows it is one of `escapes`,
    /// or `escapes` is empty.
    fn is_escape(&self, at: usize, escapes: &str) -> bool {
        escapes.is_empty()
            || self.text[at + self.char_at(at).len_utf8()..]
                .chars()
                .next()
                .is_some_and(|next| escapes.contains(next))
    }

    /// Where the escape at `at` ends: the escape character and the one after it, and the braces
    /// of `\u{1F600}`.
    pub(super) fn escape_end(&self, at: usize) -> usize {
        let mut end = at + self.char_at(at).len_utf8();
        if end >= self.bytes.len() {
            return end;
        }
        let next = self.char_at(end);
        end += next.len_utf8();
        if matches!(next, 'u' | 'x')
            && self.text[end..].starts_with('{')
            && let Some(close) = self.text[end..].find('}').filter(|i| *i < 12)
        {
            end += close + 1;
        } else if next == 'u' {
            // `\u2014`: four hex digits at most.
            end += self.text[end..]
                .bytes()
                .take(4)
                .take_while(u8::is_ascii_hexdigit)
                .count();
        } else if next == 'U' {
            // `\U0001F600`: eight hex digits at most.
            end += self.text[end..]
                .bytes()
                .take(8)
                .take_while(u8::is_ascii_hexdigit)
                .count();
        } else if next == 'x' {
            // `\x08`: two hex digits at most.
            end += self.text[end..]
                .bytes()
                .take(2)
                .take_while(u8::is_ascii_hexdigit)
                .count();
        } else if next.is_digit(8) {
            // `\012`: three octal digits at most.
            end += self.text[end..]
                .bytes()
                .take(2)
                .take_while(|b| (b'0'..=b'7').contains(b))
                .count();
        }
        end
    }

    /// The interpolation at `at`, if one starts there.
    fn interpolated(&self, at: usize, interpolations: &[Interpolation]) -> Option<Interpolated> {
        let rest = &self.text[at..];
        for interpolation in interpolations {
            match interpolation {
                Interpolation::Variable(sign) => {
                    let mut chars = rest.chars();
                    if chars.next() != Some(*sign) || !chars.next().is_some_and(is_word_start) {
                        continue;
                    }
                    let mut end = self.word_end(at + sign.len_utf8());
                    // `$user->name` and `$rows[0]`, as PHP reads a simple interpolation.
                    if self.text[end..].starts_with("->")
                        && self.text[end + 2..].starts_with(is_word_start)
                    {
                        end = self.word_end(end + 2);
                    } else if self.text[end..].starts_with('[')
                        && let Some(close) = self.text[end..].find(']')
                    {
                        end += close + 1;
                    }
                    return Some(Interpolated::Variable(end));
                }
                Interpolation::Fixed(written) => {
                    if rest.starts_with(&**written) {
                        return Some(Interpolated::Variable(at + written.len()));
                    }
                }
                Interpolation::Block { open, code, close } => {
                    if !rest.starts_with(&**open) {
                        continue;
                    }
                    if open.len() == 1 && rest[1..].starts_with(&**open) {
                        return Some(Interpolated::Text(at + 2));
                    }
                    return Some(Interpolated::Code {
                        from: *code,
                        close: *close,
                    });
                }
            }
        }
        None
    }

    /// Where an interpolation at `at` ends, past the code it holds, if one starts there.
    fn interpolation(&self, at: usize, interpolations: &[Interpolation]) -> Option<usize> {
        Some(match self.interpolated(at, interpolations)? {
            Interpolated::Variable(end) | Interpolated::Text(end) => end,
            Interpolated::Code { from, close } => {
                let open = if close == ')' { '(' } else { '{' };
                self.balanced(at + from, open, close)
            }
        })
    }

    /// Where the bracket open just before `from` closes, past what strings hold.
    pub(super) fn balanced(&self, from: usize, open: char, close: char) -> usize {
        let mut depth = 1usize;
        let mut at = from;
        while at < self.bytes.len() {
            let c = self.char_at(at);
            if c == open {
                depth += 1;
            } else if c == close {
                depth -= 1;
                if depth == 0 {
                    return at + c.len_utf8();
                }
            } else if let Some(rule) = self
                .rules
                .strings
                .iter()
                .find(|rule| rule.raw.is_none() && self.text[at..].starts_with(&*rule.open))
            {
                at += rule.open.len();
                while at < self.bytes.len() && !self.text[at..].starts_with(&*rule.close) {
                    let inner = self.char_at(at);
                    at = if Some(inner) == rule.escape {
                        self.escape_end(at)
                    } else {
                        at + inner.len_utf8()
                    };
                }
                at += rule.close.len();
                continue;
            }
            at += c.len_utf8();
        }
        self.bytes.len()
    }

    pub(super) fn heredoc(&mut self) -> bool {
        let rules = self.rules;
        let Some(rule) = rules
            .heredocs
            .iter()
            .find(|rule| self.text[self.at..].starts_with(&*rule.open))
        else {
            return false;
        };
        let mut at = self.at + rule.open.len();
        at += self.text[at..]
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .count();
        let quote = self.text[at..]
            .chars()
            .next()
            .filter(|c| *c == '"' || *c == '\'');
        if let Some(quote) = quote {
            at += quote.len_utf8();
        }
        let name_end = self.word_end(at);
        if name_end == at {
            return false;
        }
        let name = &self.text[at..name_end];
        let mut head_end = name_end;
        if let Some(quote) = quote {
            if !self.text[head_end..].starts_with(quote) {
                return false;
            }
            head_end += quote.len_utf8();
        }
        let Some(newline) = self.text[head_end..].find('\n') else {
            return false;
        };
        let body = head_end + newline + 1;
        // The terminator: the name alone at the start of a line, after its indentation.
        let mut line = body;
        let (body_end, end) = loop {
            if line >= self.bytes.len() {
                break (self.bytes.len(), self.bytes.len());
            }
            let indent = self.text[line..]
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .count();
            let after = line + indent;
            if self.text[after..].starts_with(name)
                && !self.text[after + name.len()..].starts_with(is_word)
            {
                break (line, after + name.len());
            }
            match self.text[line..].find('\n') {
                Some(i) => line += i + 1,
                None => line = self.bytes.len(),
            }
        };
        if rule.skip {
            // A heredoc's body is another program's input, and no text: `cat <<EOF`.
        } else if quote.is_some() && quote == rule.raw {
            self.lines(body, body_end);
        } else {
            let string = StringRule {
                open: rule.open.clone(),
                close: "\u{0}".into(),
                raw: None,
                escape: rule.escape,
                escapes: rule.escapes.clone(),
                prefixes: Vec::new(),
                interpolate: rule.interpolate.clone(),
                skip: false,
                whole: false,
                cut: true,
                value: false,
                doubled: false,
                spec: None,
                stops: Vec::new(),
            };
            self.content_until(&string, body, body_end);
        }
        self.at = end;
        true
    }

    /// The text from `from` to `to`, a line at a time: a heredoc's lines are its pieces.
    fn lines(&mut self, from: usize, to: usize) {
        let mut piece = from;
        for (i, _) in self.text[from..to].match_indices('\n') {
            self.push(piece, from + i, Kind::String);
            piece = from + i + 1;
        }
        self.push(piece, to, Kind::String);
    }

    /// The text of a heredoc from `from` to `to`, a line at a time, cut around escapes and
    /// interpolations.
    fn content_until(&mut self, rule: &StringRule, from: usize, to: usize) {
        let mut piece = from;
        let mut at = from;
        while at < to {
            let c = self.char_at(at);
            if c == '\n' {
                self.push(piece, at, Kind::String);
                at += 1;
                piece = at;
                continue;
            }
            if Some(c) == rule.escape && self.is_escape(at, &rule.escapes) {
                self.push(piece, at, Kind::String);
                at = self.escape_end(at).min(to);
                piece = at;
                continue;
            }
            if let Some(end) = self.interpolation(at, &rule.interpolate) {
                self.push(piece, at, Kind::String);
                at = end.min(to);
                piece = at;
                continue;
            }
            at += c.len_utf8();
        }
        self.push(piece, to, Kind::String);
    }

    /// A character literal, `'a'` or `'\n'`, read past; `'a` alone is a lifetime or a label, and
    /// not one.
    pub(super) fn character(&mut self) -> bool {
        let c = self.char_at(self.at);
        let Some(rule) = self.rules.chars.iter().find(|rule| rule.quote == c) else {
            return false;
        };
        let mut at = self.at + c.len_utf8();
        if at >= self.bytes.len() {
            return false;
        }
        let inner = self.char_at(at);
        if Some(inner) == rule.escape {
            at = self.escape_end(at);
        } else if inner == rule.quote || inner == '\n' {
            return false;
        } else {
            at += inner.len_utf8();
        }
        if !self.text[at..].starts_with(rule.quote) {
            return false;
        }
        self.at = at + rule.quote.len_utf8();
        self.declarer.value(self.depth, self.out);
        self.value_ended = true;
        true
    }

    /// Whether `c` begins the format's spec of an interpolation's code, `{count:>8}`, which is
    /// passed to the bracket that closes it, nested replacements and all, `{x:{width}}`.
    pub(super) fn spec(&mut self, c: char) -> bool {
        let Some(suspended) = self.suspended.last() else {
            return false;
        };
        let Resume::String(index) = suspended.resume else {
            return false;
        };
        if suspended.depth + 1 != self.depth || self.rules.strings[index].spec != Some(c) {
            return false;
        }
        let close = suspended.close;
        let mut nested = 0usize;
        for (i, c) in self.text[self.at..].char_indices() {
            if c == close && nested == 0 {
                self.at += i;
                return true;
            }
            match c {
                '{' => nested += 1,
                '}' => nested = nested.saturating_sub(1),
                '\n' => break,
                _ => {}
            }
        }
        false
    }
}
