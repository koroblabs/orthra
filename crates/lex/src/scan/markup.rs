//! A markup language: text between tags is prose, cut at entities; a comment is a comment; a tag
//! is read for the attributes whose value is text; an element of `skip` is passed whole; and a
//! region of `embed`, a page's `<script>` or `<style>`, a template's `{{ ... }}`, is read by its
//! own language's rules.

use memchr::memmem;

use super::{Scanner, is_word};
use crate::{
    Kind,
    rules::{Embed, Markup},
};

/// Whether `text` is one word, with no space in it, past the spaces around it.
fn one_word(text: &str) -> bool {
    let word = text.trim();
    !word.is_empty() && !word.contains(char::is_whitespace)
}

/// A tag's attribute, as read: its name, and its quoted value's range.
struct Attribute {
    name: (usize, usize),
    value: Option<(usize, usize)>,
}

impl<'r> Scanner<'r, '_> {
    pub(super) fn markup(&mut self, markup: &Markup) {
        let len = self.bytes.len();
        let entity = markup.entity.and_then(|c| u8::try_from(c).ok());
        let rules = self.rules;
        let mut text = 0;
        let mut at = 0;
        // Where the last start tag ended: text from there to an end tag is all its element holds.
        let mut opened = None;
        while at < len {
            let Some(next) = self.next_stop(at, &rules.markup_stops) else {
                break;
            };
            at = next;
            // A comment of the language's own, `{# ... #}`, and a template's code.
            if let Some(end) = self.template_at(at) {
                self.push(text, at, Kind::Prose);
                at = end;
                text = at;
                continue;
            }
            if Some(self.bytes[at]) == entity {
                // `&amp;`, `&#8212;`: an entity cuts the text, and is no part of a word.
                let name = at + 1;
                let end = name
                    + self.bytes[name..]
                        .iter()
                        .take(32)
                        // `&jclark-xmltest;`: an XML entity's name holds `-`, `_`, `.` and `:`.
                        .take_while(|b| {
                            b.is_ascii_alphanumeric()
                                || matches!(**b, b'#' | b'-' | b'_' | b'.' | b':')
                        })
                        .count();
                if end > name && self.bytes.get(end) == Some(&b';') {
                    self.push(text, at, Kind::Prose);
                    at = end + 1;
                    text = at;
                } else {
                    at += 1;
                }
                continue;
            }
            let rest = &self.text[at..];
            // `<![CDATA[ if (a > b) ]]>`: somebody's script, SQL or markup, no text, to its own
            // close.
            if rest.starts_with("<![CDATA[") {
                self.push(text, at, Kind::Prose);
                at = memmem::find(&self.bytes[at + 9..], b"]]>").map_or(len, |i| at + 9 + i + 3);
                text = at;
                continue;
            }
            if rest.starts_with("<!--") {
                self.push(text, at, Kind::Prose);
                let end =
                    memmem::find(&self.bytes[at + 4..], b"-->").map_or(len, |i| at + 4 + i + 3);
                self.push(at, end, Kind::Comment);
                at = end;
                text = at;
                continue;
            }
            if self.bytes[at] != b'<' {
                at += 1;
                continue;
            }
            if let Some(embed) = self.embed_at(at) {
                self.push(text, at, Kind::Prose);
                let mut body = at + embed.open.len();
                if let Some(head) = &embed.head {
                    body = memmem::find(&self.bytes[body..], head.as_bytes())
                        .map_or(len, |i| body + i + head.len());
                }
                let close =
                    find(&self.text[body..], &embed.close, embed.nocase).map_or(len, |i| body + i);
                // `<script type="application/json">` is no script.
                let read = self.attribute_in(at, embed) != Some(false);
                if read && !embed.skip {
                    self.region(body, close, &embed.language, embed.inside);
                }
                at = memchr::memchr(b'>', &self.bytes[close..]).map_or(len, |i| close + i + 1);
                text = at;
                continue;
            }
            if rest.starts_with("</") || rest.starts_with("<!") || rest.starts_with("<?") {
                // `<version>3.11.0</version>`: a word that is all its element holds is a value.
                let kind = if markup.values
                    && rest.starts_with("</")
                    && opened == Some(text)
                    && one_word(&self.text[text..at])
                {
                    Kind::Value
                } else {
                    Kind::Prose
                };
                self.push(text, at, kind);
                at = memchr::memchr(b'>', &self.bytes[at..]).map_or(len, |i| at + i + 1);
                text = at;
                continue;
            }
            if !self.bytes.get(at + 1).is_some_and(u8::is_ascii_alphabetic) {
                at += 1;
                continue;
            }
            self.push(text, at, Kind::Prose);
            let start = at;
            let (name, attributes, end, closed) = self.tag(at + 1);
            let tag = &self.text[name.0..name.1];
            for attribute in &attributes {
                let named = &self.text[attribute.name.0..attribute.name.1];
                // `xlink:title`: the name past its namespace's prefix.
                let local = match named.rsplit_once(':') {
                    Some((_, local)) if markup.namespaces => local,
                    _ => named,
                };
                let read = markup.attributes.iter().any(|a| {
                    if markup.cased {
                        **a == *named || **a == *local
                    } else {
                        a.eq_ignore_ascii_case(named) || a.eq_ignore_ascii_case(local)
                    }
                }) || markup.when.iter().any(|when| {
                    when.tag.eq_ignore_ascii_case(tag)
                        && when.attribute.eq_ignore_ascii_case(named)
                        && attributes.iter().any(|other| {
                            let key = &self.text[other.name.0..other.name.1];
                            when.keys.iter().any(|k| k.eq_ignore_ascii_case(key))
                                && other.value.is_some_and(|(from, to)| {
                                    let value = &self.text[from..to];
                                    when.values.iter().any(|v| v.eq_ignore_ascii_case(value))
                                })
                        })
                });
                if read && let Some((mut from, mut to)) = attribute.value {
                    // `android:text="OK"`, its quotes in it, as tree-sitter-xml's value.
                    if markup.quoted
                        && from > 0
                        && matches!(self.bytes[from - 1], b'"' | b'\'')
                        && self.bytes.get(to) == Some(&self.bytes[from - 1])
                    {
                        from -= 1;
                        to += 1;
                    }
                    self.value_text(from, to);
                }
            }
            at = end;
            opened = (!closed).then_some(end);
            if !closed
                && markup
                    .skip
                    .iter()
                    .any(|skip| skip.eq_ignore_ascii_case(tag))
            {
                let close = format!("</{tag}");
                at = find(&self.text[end..], &close, true)
                    .and_then(|i| {
                        memchr::memchr(b'>', &self.bytes[end + i..]).map(|j| end + i + j + 1)
                    })
                    .unwrap_or(len);
                self.push(start, at, Kind::Skip);
            }
            text = at;
        }
        self.push(text, len, Kind::Prose);
    }

    /// The embed whose open is at `at`: a tag's, `<script`, only where its name ends; a
    /// directive's, `@if`, only where no word ends and a word follows.
    /// Whether the tag at `at` has the embed's `attribute` with one of its `values`: `None` when it
    /// has no such attribute, or the embed names none.
    fn attribute_in(&self, at: usize, embed: &Embed) -> Option<bool> {
        let wanted = embed.attribute.as_deref()?;
        let (_, attributes, _, _) = self.tag(at + 1);
        let (from, to) = attributes
            .iter()
            .find(|a| self.text[a.name.0..a.name.1].eq_ignore_ascii_case(wanted))
            .and_then(|a| a.value)?;
        let value = self.text[from..to].trim();
        Some(embed.values.iter().any(|v| v.eq_ignore_ascii_case(value)))
    }

    /// The embed that opens at `at`: one of `requires` whose attribute the tag has, asked first,
    /// `<script lang="ts">`, or else the first that opens there.
    fn embed_at(&self, at: usize) -> Option<&'r Embed> {
        let rules = self.rules;
        let opens = |embed: &&Embed| self.embed_opens(at, embed);
        rules
            .embeds
            .iter()
            .filter(|embed| embed.requires)
            .filter(opens)
            .find(|embed| self.attribute_in(at, embed) == Some(true))
            .or_else(|| {
                rules
                    .embeds
                    .iter()
                    .filter(|embed| !embed.requires)
                    .find(opens)
            })
    }

    /// Whether `embed` opens at `at`.
    fn embed_opens(&self, at: usize, embed: &Embed) -> bool {
        let rest = &self.text[at..];
        if !starts_with(rest, &embed.open, embed.nocase) {
            return false;
        }
        let after = &rest[embed.open.len()..];
        if embed.word {
            return !self.text[..at].ends_with(is_word) && after.starts_with(char::is_alphabetic);
        }
        !(embed.open.ends_with(char::is_alphanumeric)
            && after.starts_with(|c: char| c.is_alphanumeric() || c == '-'))
    }

    /// A comment of the language's rules or an embed that opens with no `<`, at `at`: read, and
    /// where the text resumes after it.
    fn template_at(&mut self, at: usize) -> Option<usize> {
        let byte = self.bytes[at];
        if byte == b'<' || self.rules.value_stops.binary_search(&byte).is_err() {
            return None;
        }
        let len = self.bytes.len();
        let rest = &self.text[at..];
        if let Some(rule) = self
            .rules
            .comments
            .iter()
            .find(|rule| rest.starts_with(&*rule.open))
        {
            // The comment's text, between its delimiters: what a doc comment's lines are read from,
            // a PHPDoc block in Drupal's `{# /** ... */ #}`.
            let body = at + rule.open.len();
            let (text, end) = match &rule.close {
                Some(close) => memmem::find(&self.bytes[body..], close.as_bytes())
                    .map_or((len, len), |i| (body + i, body + i + close.len())),
                None => {
                    let line = memchr::memchr(b'\n', &self.bytes[body..]).map_or(len, |i| body + i);
                    (line, line)
                }
            };
            self.push(body, text, if rule.doc { Kind::Doc } else { Kind::Comment });
            return Some(end);
        }
        let embed = self.embed_at(at)?;
        let body = at + embed.open.len();
        if embed.word {
            // `@if ($admin)`: the directive's name, and the code in its brackets.
            let name = self.word_end(body);
            let spaced = name
                + self.bytes[name..]
                    .iter()
                    .take_while(|b| **b == b' ' || **b == b'\t')
                    .count();
            let Some(open) = embed
                .args
                .filter(|open| self.text[spaced..].starts_with(*open))
            else {
                return Some(name);
            };
            let end = self.bracket_end(spaced, open);
            if !embed.skip {
                let inner = (end - 1).max(spaced + 1);
                self.region(spaced + 1, inner, &embed.language, embed.inside);
            }
            return Some(end);
        }
        // Svelte's `{fn({ a })}`: a close of one bracket, the one its open ends with, is the
        // balanced one.
        let balanced = match embed.open.as_bytes().last() {
            Some(b'{') => embed.close.as_ref() == "}",
            Some(b'(') => embed.close.as_ref() == ")",
            Some(b'[') => embed.close.as_ref() == "]",
            _ => false,
        };
        let close = if balanced {
            let open = at + embed.open.len() - 1;
            let bracket = char::from(self.bytes[open]);
            self.bracket_end(open, bracket).saturating_sub(1).max(body)
        } else {
            find(&self.text[body..], &embed.close, embed.nocase).map_or(len, |i| body + i)
        };
        if !embed.skip {
            self.region(body, close, &embed.language, embed.inside);
        }
        Some((close + embed.close.len()).min(len))
    }

    /// Where the bracket `open` at `at` closes, past the brackets and the quoted strings in it.
    fn bracket_end(&self, at: usize, open: char) -> usize {
        let close = match open {
            '(' => b')',
            '[' => b']',
            _ => b'}',
        };
        let open = open as u8;
        let mut depth = 0u32;
        let mut quote = None;
        let mut i = at;
        while let Some(&byte) = self.bytes.get(i) {
            match quote {
                Some(_) if byte == b'\\' => i += 1,
                Some(q) if byte == q => quote = None,
                Some(_) => {}
                None if byte == b'\'' || byte == b'"' => quote = Some(byte),
                None if byte == open => depth += 1,
                None if byte == close => {
                    depth -= 1;
                    if depth == 0 {
                        return i + 1;
                    }
                }
                None => {}
            }
            i += 1;
        }
        self.bytes.len()
    }

    /// An attribute's value read as text: cut around a template's code or comment in it,
    /// `title="{{ 'Close'|t }}"`.
    fn value_text(&mut self, from: usize, to: usize) {
        let mut piece = from;
        let mut at = from;
        while at < to {
            let Some(next) = self
                .next_stop(at, &self.rules.value_stops)
                .filter(|next| *next < to)
            else {
                break;
            };
            match self.template_at(next) {
                Some(end) => {
                    self.push(piece, next, Kind::String);
                    at = end.min(to);
                    piece = at;
                }
                None => at = next + 1,
            }
        }
        self.push(piece, to, Kind::String);
    }

    /// The start tag whose name begins at `from`: its name, its attributes, where it ends, and
    /// whether it closes itself.
    fn tag(&self, from: usize) -> ((usize, usize), Vec<Attribute>, usize, bool) {
        let len = self.bytes.len();
        let name_end = from
            + self.bytes[from..]
                .iter()
                .take_while(|b| b.is_ascii_alphanumeric() || **b == b'-' || **b == b':')
                .count();
        let mut attributes = Vec::new();
        let mut at = name_end;
        loop {
            while self.bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
                at += 1;
            }
            match self.bytes.get(at) {
                None => return ((from, name_end), attributes, len, false),
                Some(b'>') => return ((from, name_end), attributes, at + 1, false),
                Some(b'/') if self.bytes.get(at + 1) == Some(&b'>') => {
                    return ((from, name_end), attributes, at + 2, true);
                }
                _ => {}
            }
            let start = at;
            // Svelte's `{value}`, `{...props}`, `{@attach x => y}`: code, to its balanced `}`.
            if self.bytes.get(at) == Some(&b'{') {
                at = self.bracket_end(at, '{');
                continue;
            }
            while self
                .bytes
                .get(at)
                .is_some_and(|b| !b.is_ascii_whitespace() && !matches!(b, b'=' | b'>' | b'/'))
            {
                at += 1;
            }
            if at == start {
                at += 1;
                continue;
            }
            let name = (start, at);
            while self.bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
                at += 1;
            }
            let mut value = None;
            if self.bytes.get(at) == Some(&b'=') {
                at += 1;
                while self.bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
                    at += 1;
                }
                match self.bytes.get(at) {
                    Some(&quote @ (b'"' | b'\'')) => {
                        let open = at + 1;
                        let close =
                            memchr::memchr(quote, &self.bytes[open..]).map_or(len, |i| open + i);
                        value = Some((open, close));
                        at = (close + 1).min(len);
                    }
                    // `onclick={() => (open = !open)}`: code, whose `>` ends no tag.
                    Some(b'{') => at = self.bracket_end(at, '{'),
                    _ => {
                        while self
                            .bytes
                            .get(at)
                            .is_some_and(|b| !b.is_ascii_whitespace() && *b != b'>')
                        {
                            at += 1;
                        }
                    }
                }
            }
            attributes.push(Attribute { name, value });
        }
    }
}

fn starts_with(text: &str, prefix: &str, nocase: bool) -> bool {
    if nocase {
        text.len() >= prefix.len()
            && text.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
    } else {
        text.starts_with(prefix)
    }
}

fn find(text: &str, needle: &str, nocase: bool) -> Option<usize> {
    if !nocase {
        return text.find(needle);
    }
    let bytes = text.as_bytes();
    let needle = needle.as_bytes();
    let first = needle.first()?;
    let mut at = 0;
    while let Some(i) = memchr::memchr2(
        first.to_ascii_lowercase(),
        first.to_ascii_uppercase(),
        &bytes[at..],
    ) {
        let start = at + i;
        if bytes.len() >= start + needle.len()
            && bytes[start..start + needle.len()].eq_ignore_ascii_case(needle)
        {
            return Some(start);
        }
        at = start + 1;
    }
    None
}
