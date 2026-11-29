//! A markup language: text between tags is prose, cut at entities; a comment is a comment; a tag
//! is read for the attributes whose value is text; an element of `skip` is passed whole; and a
//! region of `embed`, a page's `<script>` or `<style>`, is read by its own language's rules.

use memchr::memmem;

use super::Scanner;
use crate::{Kind, rules::Markup};

/// A tag's attribute, as read: its name, and its quoted value's range.
struct Attribute {
    name: (usize, usize),
    value: Option<(usize, usize)>,
}

impl Scanner<'_> {
    pub(super) fn markup(&mut self, markup: &Markup) {
        let len = self.bytes.len();
        let entity = markup.entity.and_then(|c| u8::try_from(c).ok());
        let mut text = 0;
        let mut at = 0;
        while at < len {
            let next = match entity {
                Some(entity) => memchr::memchr2(b'<', entity, &self.bytes[at..]),
                None => memchr::memchr(b'<', &self.bytes[at..]),
            };
            let Some(next) = next else {
                break;
            };
            at += next;
            if self.bytes[at] != b'<' {
                // `&amp;`, `&#8212;`: an entity cuts the text, and is no part of a word.
                let name = at + 1;
                let end = name
                    + self.bytes[name..]
                        .iter()
                        .take(32)
                        .take_while(|b| b.is_ascii_alphanumeric() || **b == b'#')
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
            if rest.starts_with("<!--") {
                self.push(text, at, Kind::Prose);
                let end =
                    memmem::find(&self.bytes[at + 4..], b"-->").map_or(len, |i| at + 4 + i + 3);
                self.push(at, end, Kind::Comment);
                at = end;
                text = at;
                continue;
            }
            let rules = self.rules;
            if let Some(embed) = rules.embeds.iter().find(|embed| {
                starts_with(rest, &embed.open, embed.nocase)
                    && !rest[embed.open.len()..]
                        .starts_with(|c: char| c.is_alphanumeric() || c == '-')
            }) {
                self.push(text, at, Kind::Prose);
                let mut body = at + embed.open.len();
                if let Some(head) = &embed.head {
                    body = memmem::find(&self.bytes[body..], head.as_bytes())
                        .map_or(len, |i| body + i + head.len());
                }
                let close =
                    find(&self.text[body..], &embed.close, embed.nocase).map_or(len, |i| body + i);
                // `<script type="application/json">` is no script.
                let read = embed.attribute.as_ref().is_none_or(|wanted| {
                    let (_, attributes, _, _) = self.tag(at + 1);
                    attributes
                        .iter()
                        .find(|a| self.text[a.name.0..a.name.1].eq_ignore_ascii_case(wanted))
                        .and_then(|a| a.value)
                        .is_none_or(|(from, to)| {
                            let value = self.text[from..to].trim();
                            embed.values.iter().any(|v| v.eq_ignore_ascii_case(value))
                        })
                });
                if read {
                    self.region(body, close, &embed.language);
                }
                at = memchr::memchr(b'>', &self.bytes[close..]).map_or(len, |i| close + i + 1);
                text = at;
                continue;
            }
            if rest.starts_with("</") || rest.starts_with("<!") || rest.starts_with("<?") {
                self.push(text, at, Kind::Prose);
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
                let read = markup
                    .attributes
                    .iter()
                    .any(|a| a.eq_ignore_ascii_case(named))
                    || markup.when.iter().any(|when| {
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
                if read && let Some((from, to)) = attribute.value {
                    self.push(from, to, Kind::String);
                }
            }
            at = end;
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
