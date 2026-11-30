//! The text of strings, and character literals: where a string ends, cut around its escapes and
//! interpolations.

use super::{Resume, Scanner, Suspended, is_word, is_word_start, to_size};
use crate::{
    Kind,
    rules::{CharRule, Interpolation, StringRule},
};

/// Whether `key` is `pattern`, whose `*` at an end stands for the rest of a camelCase name: `*Phase`
/// is `buildPhase`, `pre*` is `preBuild` and not `prefix`.
fn key_matches(pattern: &str, key: &str) -> bool {
    if let Some(suffix) = pattern.strip_prefix('*') {
        key.len() > suffix.len() && key.ends_with(suffix)
    } else if let Some(prefix) = pattern.strip_suffix('*') {
        key.strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()))
    } else {
        pattern == key
    }
}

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
    /// How long `opener` is where the scan is, if it is there; `spaced`, each space of it any run
    /// of spaces and line breaks: `CACHE BOOL` and its doc on the line below.
    fn opener_at(&self, opener: &str, spaced: bool) -> Option<usize> {
        let rest = &self.bytes[self.at..];
        if !spaced {
            return rest.starts_with(opener.as_bytes()).then_some(opener.len());
        }
        let mut at = 0;
        for byte in opener.bytes() {
            if byte == b' ' {
                let spaces = rest[at..]
                    .iter()
                    .take_while(|byte| byte.is_ascii_whitespace())
                    .count();
                if spaces == 0 {
                    return None;
                }
                at += spaces;
            } else if rest.get(at) == Some(&byte) {
                at += 1;
            } else {
                return None;
            }
        }
        Some(at)
    }

    /// Whether `rule` may open here: one with no `keys`, or one assigned on its line to a key of
    /// them, the last part of a dotted name, `nmt.script = ''`.
    fn keyed(&self, rule: &StringRule) -> bool {
        if rule.keys.is_empty() {
            return true;
        }
        let line = &self.bytes[..self.at];
        let before = line.trim_ascii_end();
        let Some(before) = before.strip_suffix(b"=") else {
            return false;
        };
        if before.ends_with(b"=") || before.ends_with(b"!") || before.ends_with(b"<") {
            return false;
        }
        let before = before.trim_ascii_end();
        let start = before.len()
            - before
                .iter()
                .rev()
                .take_while(|byte| self.rules.names(**byte))
                .count();
        let Ok(key) = std::str::from_utf8(&before[start..]) else {
            return false;
        };
        // Not past the line: a point kept at its start reads it again.
        if key.is_empty() || line[start..].contains(&b'\n') {
            return false;
        }
        rule.keys.iter().any(|pattern| key_matches(pattern, key))
    }

    /// Whether `rule` may open here: one with no `follows`, or one whose line holds one of them
    /// before it, word for word, a `"*"` any quoted label: `resource "aws_vpc" "main"`.
    fn follows(&self, rule: &StringRule) -> bool {
        if rule.follows.is_empty() {
            return true;
        }
        let start = self.text[..self.at].rfind('\n').map_or(0, |i| i + 1);
        let before = &self.text[start..self.at];
        rule.follows.iter().any(|pattern| {
            let mut words = before.split_ascii_whitespace();
            pattern.split(' ').all(|want| {
                words.next().is_some_and(|word| {
                    if want == "\"*\"" {
                        word.len() >= 2 && word.starts_with('"') && word.ends_with('"')
                    } else {
                        word == want
                    }
                })
            }) && words.next().is_none()
        })
    }

    pub(super) fn string(&mut self) -> bool {
        let rules = self.rules;
        for (opener, index, _) in &rules.openers {
            let rule = &rules.strings[*index];
            let Some(opened) = self.opener_at(opener, rule.spaced) else {
                continue;
            };
            // A prefix or a raw string's `r` opens one only at the start of a word.
            if opener.starts_with(is_word) && self.after_word(self.at) {
                continue;
            }
            if !self.inside(rule) || !self.keyed(rule) || !self.follows(rule) {
                continue;
            }
            let mut content = self.at + opened;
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
                // `""""` ... `""""`: as many of its quote as it opened with, `"""` inside.
                None if rule.repeats => {
                    let quote = rule.close.chars().next().unwrap_or('"');
                    let more = self.text[content..]
                        .chars()
                        .take_while(|c| *c == quote)
                        .count();
                    content += more * quote.len_utf8();
                    let mut close = rule.close.to_string();
                    close.extend(std::iter::repeat_n(quote, more));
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
                self.declarer.skipped_string();
            } else if !rule.annotation {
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
                // `"GATTACA"B`: a byte string, no text, read past with its suffix.
                if let Some(suffix) = rule
                    .suffixes
                    .iter()
                    .find(|suffix| self.text[end..].starts_with(&***suffix))
                {
                    let past = end + suffix.len();
                    self.push(start, past, Kind::Skip);
                    self.at = past;
                    self.value_ended = true;
                    return true;
                }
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
            self.at = self.content(*index, content, close, skipped);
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
    pub(super) fn content(&mut self, index: usize, from: usize, close: &str, skip: bool) -> usize {
        let rules = self.rules;
        let rule = &rules.strings[index];
        // A string that is skipped pushes nothing, after an interpolation either: `%r{a#{b}c}`.
        let kind = (!(rule.skip || skip)).then(|| rule.kind());
        let raw = rule.raw.is_some();
        let mut piece = from;
        let mut at = from;
        // The brackets of `nests` open in it: `%r{\d{3}}`.
        let mut nested = 0u32;
        while at < self.bytes.len() {
            let Some(next) = self.next_stop(at, &rule.stops) else {
                break;
            };
            at = next;
            if self.bytes[at..].starts_with(close.as_bytes()) {
                // Nix's `''$`, `'''`: the close and one of these are an escape.
                if let Some(after) = rule
                    .unless
                    .iter()
                    .find(|after| self.text[at + close.len()..].starts_with(&***after))
                {
                    at += close.len() + after.len();
                    continue;
                }
                if rule.doubled && self.bytes[at + close.len()..].starts_with(close.as_bytes()) {
                    at += 2 * close.len();
                    continue;
                }
                if nested > 0 {
                    nested -= 1;
                    at += close.len();
                    continue;
                }
                self.push_piece(piece, at, kind);
                self.value_ended = true;
                return at + close.len();
            }
            if !raw && let Some(found) = self.interpolated(at, &rule.interpolate) {
                match found {
                    Interpolated::Text(end) => at = end,
                    Interpolated::Variable(end) => {
                        self.push_piece(piece, at, kind);
                        at = end;
                        piece = at;
                    }
                    Interpolated::Code { from, close } => {
                        self.push_piece(piece, at, kind);
                        self.suspended.push(Suspended {
                            depth: self.depth,
                            brackets: self.brackets.len(),
                            close,
                            resume: Resume::String { index, skip },
                        });
                        self.depth += 1;
                        self.value_ended = false;
                        return at + from;
                    }
                }
                continue;
            }
            if rule.nests == Some(self.bytes[at]) {
                nested += 1;
                at += 1;
                continue;
            }
            if rule.holds == Some(self.bytes[at]) {
                at = self.held_end(at);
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
                self.push_piece(piece, at, kind);
                let escaped = self.bytes.get(at + 1) == Some(&b'\\');
                at = self.escape_end(at);
                // `"\\emph{x}"`: a LaTeX command's name, after an escaped backslash.
                if rule.commands && escaped {
                    at += self.bytes[at..]
                        .iter()
                        .take_while(|byte| byte.is_ascii_alphabetic())
                        .count();
                }
                piece = at;
                continue;
            }
            at += c.len_utf8();
        }
        self.push_piece(piece, self.bytes.len(), kind);
        self.bytes.len()
    }

    /// A piece of a string's text, unless the string is skipped.
    fn push_piece(&mut self, from: usize, to: usize, kind: Option<Kind>) {
        if let Some(kind) = kind {
            self.push(from, to, kind);
        }
    }

    /// Where a string read whole, from `from`, ends after its `close`: past its escapes, its
    /// doubled closes and the code of its interpolations.
    pub(super) fn string_end(&self, rule: &StringRule, from: usize, close: &str) -> usize {
        let raw = rule.raw.is_some();
        let mut at = from;
        let mut nested = 0u32;
        while let Some(next) = self.next_stop(at, &rule.stops) {
            at = next;
            if self.bytes[at..].starts_with(close.as_bytes()) {
                // Nix's `''$`, `'''`: the close and one of these are an escape.
                if let Some(after) = rule
                    .unless
                    .iter()
                    .find(|after| self.text[at + close.len()..].starts_with(&***after))
                {
                    at += close.len() + after.len();
                    continue;
                }
                if rule.doubled && self.bytes[at + close.len()..].starts_with(close.as_bytes()) {
                    at += 2 * close.len();
                    continue;
                }
                if nested > 0 {
                    nested -= 1;
                    at += close.len();
                    continue;
                }
                return at + close.len();
            }
            if !raw && let Some(end) = self.interpolation(at, &rule.interpolate) {
                at = end;
                continue;
            }
            if rule.nests == Some(self.bytes[at]) {
                nested += 1;
                at += 1;
                continue;
            }
            if rule.holds == Some(self.bytes[at]) {
                at = self.held_end(at);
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

    /// Past the string a string holds from its quote at `at`, its backslash escapes in it: an
    /// attribute's `"... >] ..."`.
    fn held_end(&self, at: usize) -> usize {
        let quote = self.bytes[at];
        let mut end = at + 1;
        while let Some(&byte) = self.bytes.get(end) {
            match byte {
                b'\\' => end += 2,
                _ if byte == quote => return end + 1,
                _ => end += 1,
            }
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
    pub(super) fn is_escape(&self, at: usize, escapes: &str) -> bool {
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
                        && let Some(close) = self.text[end..].find([']', '"', '\n'])
                        && self.text[end + close..].starts_with(']')
                    {
                        // Not past the string's quote: Julia's `"$name[:b"` indexes nothing.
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
    pub(super) fn interpolation(
        &self,
        at: usize,
        interpolations: &[Interpolation],
    ) -> Option<usize> {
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
        if rule.prefix {
            return self.prefixed_character(rule, at, inner);
        }
        if Some(inner) == rule.escape {
            at = self.escape_end(at);
            // Haskell's `'\x2070'`, `'\160'`, `'\SOH'`: an escape of more letters and digits
            // than the common ones, up to the quote.
            let more = self.bytes[at..]
                .iter()
                .take(10)
                .take_while(|byte| byte.is_ascii_alphanumeric())
                .count();
            if self.bytes.get(at + more) == Some(&(rule.quote as u8)) {
                at += more;
            }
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

    /// The character after a prefix at `at`, `inner`: `?a`, `?"`, `?\t`, where a value begins,
    /// and not the ternary's `?` after one, nor a `?` before a word, `?abc`.
    fn prefixed_character(&mut self, rule: &CharRule, at: usize, inner: char) -> bool {
        if self.value_ended || inner.is_whitespace() {
            return false;
        }
        let end = if Some(inner) == rule.escape {
            self.escape_end(at)
        } else {
            at + inner.len_utf8()
        };
        if is_word(inner) && self.text[end..].starts_with(is_word) {
            return false;
        }
        self.at = end;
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
        let Resume::String { index, .. } = suspended.resume else {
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
