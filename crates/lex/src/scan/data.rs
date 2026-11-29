//! A data format's keys and values, by its `[keys]` rules: a key, `name: value`, `name = "value"`,
//! `"name": "value"`, is declared, each part of a dotted one, `a.b.c = 1`, and of a header's,
//! `[package]`; a value written bare, YAML's, is a string to its line's end, and a block, `|`, the
//! lines indented past its key; and a key of `values`, `run:`, has a value held to known typos.
//!
//! A key begins where one may: a line's start, a sequence's item, `- name: x`, and after a `{`, a
//! `[` or a `,`. What does not read as a key there is read as code, as everything else is.

use super::Scanner;
use crate::{Kind, rules::Keys};

impl Scanner<'_, '_> {
    /// At a place a key may begin: a key, its parts declared and its value read, or a sequence's
    /// item, or a header, or a bare value in a flow; whether one was.
    pub(super) fn key(&mut self, keys: &Keys) -> bool {
        let start = self.at;
        let column = start - self.line_at;
        // A sequence's item, `- value` or `- name: value`.
        if let Some(item) = &keys.items
            && self.text[start..].starts_with(&**item)
            && self
                .bytes
                .get(start + item.len())
                .is_none_or(|b| b.is_ascii_whitespace())
        {
            self.at = start + item.len();
            self.skip_blanks();
            if self.at >= self.bytes.len() || matches!(self.bytes[self.at], b'\n' | b'\r') {
                return true;
            }
            let item_column = self.at - self.line_at;
            if !self.key(keys) {
                self.value(keys, false, item_column.saturating_sub(1));
            }
            return true;
        }
        // A header's keys, `[package]`, `[[bin]]`, at a line's start.
        if self.text[self.line_at..start].trim().is_empty() {
            for (open, close) in &keys.headers {
                if !self.text[start..].starts_with(&**open) {
                    continue;
                }
                let Some((parts, end)) = self.key_parts(keys, start + open.len()) else {
                    return false;
                };
                if !self.text[end..].starts_with(&**close) {
                    return false;
                }
                for (from, to) in parts {
                    self.push(from, to, Kind::Declaration);
                }
                self.at = end + close.len();
                return true;
            }
        }
        if let Some((parts, end)) = self.key_parts(keys, start)
            && let Some(mark) = self.mark_after(keys, end)
        {
            let valued = parts.last().is_some_and(|&(from, to)| {
                let name = self.text[from..to].trim_matches(['"', '\'']);
                keys.values.iter().any(|value| &**value == name)
            });
            for (from, to) in parts {
                self.push(from, to, Kind::Declaration);
            }
            self.at = mark;
            self.value(keys, valued, column);
            return true;
        }
        // `[push, pull_request]`: a flow sequence's bare value; not a flow mapping's key with no
        // value, `{ name }`, which is no text.
        if keys.plain && self.flows.last() == Some(&b'[') {
            return self.value(keys, false, column);
        }
        false
    }

    /// The parts of a key from `at`, each a quoted string or a bare name, joined by `dotted`, or
    /// a free key's text; and where they end.
    fn key_parts(&self, keys: &Keys, mut at: usize) -> Option<(Vec<(usize, usize)>, usize)> {
        let mut parts = Vec::new();
        loop {
            let byte = *self.bytes.get(at)?;
            let part_start = at;
            if let Some(end) = self.quoted_end(at) {
                at = end;
            } else if keys.free {
                // Any text to a mark, on one line: `my key: value`.
                if b"-[]{}#&*!|>%@`,?".contains(&byte) {
                    return None;
                }
                let line =
                    memchr::memchr(b'\n', &self.bytes[at..]).map_or(self.bytes.len(), |i| at + i);
                let mut end = None;
                let mut i = at;
                while i < line {
                    let rest = &self.text[i..line];
                    if rest.starts_with(" #") || rest.starts_with("\t#") {
                        return None;
                    }
                    if self.depth > 0 && rest.starts_with([',', ']', '}']) {
                        return None;
                    }
                    if self.mark_after(keys, i).is_some() {
                        end = Some(i);
                        break;
                    }
                    i += self.char_at(i).len_utf8();
                }
                let end = end?;
                let trimmed = part_start + self.text[part_start..end].trim_end().len();
                parts.push((part_start, trimmed));
                return Some((parts, end));
            } else {
                while self
                    .bytes
                    .get(at)
                    .is_some_and(|b| self.rules.names(*b) || *b == b'-')
                {
                    at += 1;
                }
                if at == part_start {
                    return None;
                }
            }
            parts.push((part_start, at));
            let after = self.blanks_from(at);
            if let Some(dot) = keys.dotted
                && self.text[after..].starts_with(dot)
            {
                at = self.blanks_from(after + dot.len_utf8());
                continue;
            }
            return Some((parts, after));
        }
    }

    /// Where the mark that ends a key is, at `at` after blanks: past it, when it is one.
    fn mark_after(&self, keys: &Keys, at: usize) -> Option<usize> {
        let at = self.blanks_from(at);
        let mark = keys
            .marks
            .iter()
            .find(|mark| self.text[at..].starts_with(&***mark))?;
        let end = at + mark.len();
        if keys.spaced && !self.bytes.get(end).is_none_or(|b| b.is_ascii_whitespace()) {
            return None;
        }
        Some(end)
    }

    /// The value from `self.at`, after its key's mark or its item's: a bare one, a block, or, for
    /// a key of `values`, whatever it is, as a value; whether one was read. `column` is its key's.
    fn value(&mut self, keys: &Keys, valued: bool, column: usize) -> bool {
        self.skip_blanks();
        // A tag or an anchor before it, read past: `!string |-`, `&defaults`.
        while self
            .bytes
            .get(self.at)
            .is_some_and(|byte| keys.tags.contains(byte))
        {
            while self
                .bytes
                .get(self.at)
                .is_some_and(|byte| !byte.is_ascii_whitespace())
            {
                self.at += 1;
            }
            self.skip_blanks();
        }
        let at = self.at;
        let len = self.bytes.len();
        if at >= len || matches!(self.bytes[at], b'\n' | b'\r') {
            // The value on the lines below, indented past its key: `args:` and its words, a
            // list, a mapping. Comments before it are comments.
            let Some(first) = self.next_content(at, column) else {
                return false;
            };
            self.comments_between(at, first);
            let opens_a_collection = {
                let line = &self.text[first..self.line_end(first)];
                line.starts_with("- ")
                    || line == "-"
                    || line.starts_with(['[', '{', '|', '>', '"', '\''])
                    || self
                        .key_parts(keys, first)
                        .is_some_and(|(_, end)| self.mark_after(keys, end).is_some())
            };
            if opens_a_collection {
                if !valued {
                    return false;
                }
                let end = self.block_end(at, column, false).unwrap_or(first);
                self.push(first, end, Kind::Value);
                self.at = end;
                return true;
            }
            if !keys.plain {
                return false;
            }
            let end = self.plain_end(first, column);
            self.bare(keys, valued, first, end);
            return true;
        }
        let byte = self.bytes[at];
        if byte == b'#' {
            return false;
        }
        // `"scripts": [`: a value only when it opens as `values_open` says.
        let valued = valued
            && (keys.values_open.is_empty()
                || keys
                    .values_open
                    .iter()
                    .any(|open| self.text[at..].starts_with(&**open)));
        let kind = if valued { Kind::Value } else { Kind::String };
        if valued {
            if matches!(byte, b'{' | b'[') {
                let close = if byte == b'{' { '}' } else { ']' };
                let end = self.balanced(at + 1, byte as char, close);
                self.push(at, end, Kind::Value);
                self.at = end;
                return true;
            }
            if let Some(end) = self.quoted_end(at) {
                self.push(at, end, Kind::Value);
                self.at = end;
                return true;
            }
        }
        if keys
            .blocks
            .iter()
            .any(|block| self.text[at..].starts_with(&**block))
        {
            let header = memchr::memchr(b'\n', &self.bytes[at..]).map_or(len, |i| at + i);
            let end = self.block_end(header, column, true).unwrap_or(header);
            self.push(at, end, kind);
            self.at = end;
            return true;
        }
        if !keys.plain || b"[]{}'\"&*!|>%@`,".contains(&byte) {
            return false;
        }
        let end = if self.depth > 0 {
            self.flow_end(at)
        } else {
            self.plain_end(at, column)
        };
        self.bare(keys, valued, at, end);
        true
    }

    /// A bare value from `at` to `end`, as text, or as a value for a key of `values`, and as
    /// nothing when it is a literal or a number, `true`, `1.17`.
    fn bare(&mut self, keys: &Keys, valued: bool, at: usize, end: usize) {
        self.at = end;
        let written = &self.text[at..end];
        if !valued && (keys.literals.iter().any(|literal| &**literal == written) || number(written))
        {
            return;
        }
        self.push(at, end, if valued { Kind::Value } else { Kind::String });
    }

    /// Where a bare value in a flow ends: at its `,`, `]` or `}`, a comment, or its line's end.
    fn flow_end(&self, at: usize) -> usize {
        let line = self.line_end(at);
        let mut end = line;
        let mut i = at;
        while i < line {
            let rest = &self.text[i..line];
            if rest.starts_with(" #")
                || rest.starts_with("\t#")
                || rest.starts_with([',', ']', '}'])
            {
                end = i;
                break;
            }
            i += self.char_at(i).len_utf8();
        }
        at + self.text[at..end].trim_end().len()
    }

    /// Where a bare value from `at` ends: its line's end or a comment, and on through the lines
    /// after it indented past `column`, up to a comment.
    fn plain_end(&self, at: usize, column: usize) -> usize {
        let len = self.bytes.len();
        let mut line_start = at;
        let mut end;
        loop {
            let line = self.line_end(line_start);
            let text = &self.text[line_start..line];
            let comment = text.find(" #").or_else(|| text.find("\t#"));
            end = line_start + text[..comment.unwrap_or(text.len())].trim_end().len();
            if comment.is_some() || line >= len {
                return end;
            }
            // The next line goes on with it when it is indented past the key and no comment.
            let mut next = line + 1;
            loop {
                let next_end = self.line_end(next);
                let next_text = &self.text[next..next_end];
                if next_text.trim().is_empty() && next_end < len {
                    next = next_end + 1;
                    continue;
                }
                self.looked(next_end + 1);
                let indent = next_text.len() - next_text.trim_start_matches([' ', '\t']).len();
                if next_text.trim().is_empty()
                    || indent <= column
                    || next_text.trim_start().starts_with('#')
                {
                    return end;
                }
                line_start = next + indent;
                break;
            }
        }
    }

    /// The first content after `from`'s line, past blank and comment lines, if it is indented
    /// past `column`.
    fn next_content(&self, from: usize, column: usize) -> Option<usize> {
        let len = self.bytes.len();
        let mut line = self.line_end(from);
        while line < len {
            let start = line + 1;
            let end = self.line_end(start);
            self.looked(end + 1);
            let text = &self.text[start..end];
            let indent = text.len() - text.trim_start_matches([' ', '\t']).len();
            let content = text.trim();
            if content.is_empty() || content.starts_with('#') {
                line = end;
                continue;
            }
            return (indent > column).then_some(start + indent);
        }
        None
    }

    /// The comment lines from `from` to `to`, read past by a value below them: `# mandatory`.
    fn comments_between(&mut self, from: usize, to: usize) {
        let mut line = self.line_end(from);
        while line < to {
            let start = line + 1;
            let end = self.line_end(start).min(to);
            let text = &self.text[start..end];
            let content = text.trim_start();
            if content.starts_with('#') {
                let at = end - content.len();
                self.push(at, at + content.trim_end().len(), Kind::Comment);
            }
            line = self.line_end(start);
        }
    }

    /// The scan has looked as far as `at`.
    fn looked(&self, at: usize) {
        self.reach.set(self.reach.get().max(at));
    }

    fn line_end(&self, from: usize) -> usize {
        memchr::memchr(b'\n', &self.bytes[from..]).map_or(self.bytes.len(), |i| from + i)
    }

    /// Where the lines after `from` indented past `column` end, blank lines between them
    /// included, and comment lines unless `content`, as a block scalar's are; none when the next
    /// line is not.
    fn block_end(&self, from: usize, column: usize, content: bool) -> Option<usize> {
        let len = self.bytes.len();
        let mut line = from;
        let mut end = None;
        while line < len {
            // Past the line break.
            let start = match memchr::memchr(b'\n', &self.bytes[line..]) {
                Some(i) => line + i + 1,
                None => break,
            };
            let next = self.line_end(start);
            self.looked(next + 1);
            let text = &self.text[start..next];
            let indent = text.len() - text.trim_start_matches([' ', '\t']).len();
            if text.trim().is_empty() {
                line = next;
                continue;
            }
            if indent <= column {
                break;
            }
            if content || !text.trim_start().starts_with('#') {
                end = Some(start + text.trim_end().len());
            }
            line = next;
        }
        end
    }

    /// Where the string that opens at `at` ends, past its close; none when none opens there.
    fn quoted_end(&self, at: usize) -> Option<usize> {
        let rules = self.rules;
        rules.openers.iter().find_map(|(opener, index, _)| {
            if !self.bytes[at..].starts_with(opener.as_bytes()) {
                return None;
            }
            let rule = &rules.strings[*index];
            (rule.raw.is_none()).then(|| self.string_end(rule, at + opener.len(), &rule.close))
        })
    }

    fn blanks_from(&self, from: usize) -> usize {
        from + self.bytes[from..]
            .iter()
            .take_while(|b| **b == b' ' || **b == b'\t')
            .count()
    }

    fn skip_blanks(&mut self) {
        self.at = self.blanks_from(self.at);
    }
}

/// Whether a bare value is a number: `42`, `-1.5`, `1e9`, `0x1F`, `.inf`, written as YAML's core
/// schema reads one.
fn number(written: &str) -> bool {
    let digits = written.strip_prefix(['-', '+']).unwrap_or(written);
    if matches!(digits, ".inf" | ".Inf" | ".INF" | ".nan" | ".NaN" | ".NAN") {
        return true;
    }
    if let Some(hex) = digits.strip_prefix("0x") {
        return !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    if let Some(octal) = digits.strip_prefix("0o") {
        return !octal.is_empty() && octal.bytes().all(|b| (b'0'..=b'7').contains(&b));
    }
    digits.parse::<f64>().is_ok() && digits.starts_with(|c: char| c.is_ascii_digit() || c == '.')
}
