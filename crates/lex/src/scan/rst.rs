//! reStructuredText, read a line at a time by its indentation: a paragraph, a title, a list's
//! item and a comment are text; a literal block after a `::`, a doctest, a table, a hyperlink
//! target and a substitution's definition are not; a directive's content is text only when it is
//! one of `prose`, an admonition's, and its argument only when one of `titled`; an option of it
//! only when one of `options`, `:caption:`. Inline markup stays in a paragraph: its ``literal``
//! and |substitution| are the host's to cut out, and a role's or a link's backticks are code to
//! the segmenter.

use super::Scanner;
use crate::{Kind, rules::Rst};

/// A line of the text: where it starts, where its text starts past its indentation, and where it
/// ends, before its newline.
#[derive(Clone, Copy)]
struct Line {
    start: usize,
    body: usize,
    end: usize,
    /// Where the next line starts.
    next: usize,
}

impl Line {
    fn indent(self) -> usize {
        self.body - self.start
    }

    fn blank(self) -> bool {
        self.body == self.end
    }
}

impl Scanner<'_, '_> {
    pub(super) fn rst(&mut self, rst: &Rst) {
        let len = self.bytes.len();
        let mut at = 0;
        // The paragraph being read: where it starts and ends, and how far in it is.
        let mut paragraph: Option<(usize, usize, usize)> = None;
        // A paragraph ended with `::`: the block indented further than it is a literal one.
        let mut literal: Option<usize> = None;
        while at < len {
            let line = self.rst_line(at);
            let next = line.next;
            if line.blank() {
                literal = literal.or(self.rst_flush(&mut paragraph));
                at = next;
                continue;
            }
            if let Some(base) = literal.take()
                && line.indent() > base
            {
                at = self.rst_block_end(line.start, base);
                continue;
            }
            let body = &self.text[line.body..line.end];
            // An explicit markup's block, and one a list's item opens with: `* .. versionadded::`.
            let item = Self::rst_bullet(body);
            let explicit = &body[item..];
            if explicit == ".." || explicit.starts_with(".. ") || explicit.starts_with("..\t") {
                self.rst_flush(&mut paragraph);
                at = self.rst_explicit(
                    rst,
                    Line {
                        body: line.body + item,
                        ..line
                    },
                );
                continue;
            }
            // A doctest, `>>> run()`, and a table, `+-----+` or `=====  =====`, to the blank line.
            if body.starts_with(">>>") || Self::rst_table(body) {
                literal = literal.or(self.rst_flush(&mut paragraph));
                at = self.rst_paragraph_end(line.start);
                continue;
            }
            // `::` alone opens a literal block; a title's underline or overline, `=====`, or a
            // transition is none of the text, and ends the paragraph above it, the title.
            if body == "::" {
                self.rst_flush(&mut paragraph);
                literal = Some(line.indent());
                at = next;
                continue;
            }
            if Self::rst_adornment(body) {
                literal = literal.or(self.rst_flush(&mut paragraph));
                at = next;
                continue;
            }
            // A field, `:param name: what it is`: its name is none of the text.
            if paragraph.is_none()
                && let Some(value) = Self::rst_field(body)
            {
                paragraph = Some((line.body + value, line.end, line.indent()));
                at = next;
                continue;
            }
            match &mut paragraph {
                Some((_, end, _)) => *end = line.end,
                None => paragraph = Some((line.body, line.end, line.indent())),
            }
            at = next;
        }
        self.rst_flush(&mut paragraph);
    }

    fn rst_line(&self, at: usize) -> Line {
        let newline = memchr::memchr(b'\n', &self.bytes[at..]).map(|i| at + i);
        let end = newline.unwrap_or(self.bytes.len());
        let body = at
            + self.bytes[at..end]
                .iter()
                .take_while(|byte| matches!(byte, b' ' | b'\t'))
                .count();
        let end = if self.bytes[body..end].iter().all(u8::is_ascii_whitespace) {
            body
        } else {
            end
        };
        // A line of spaces is blank; a line's `\r` is no text either.
        Line {
            start: at,
            body,
            end: if end > body && self.bytes[end - 1] == b'\r' {
                end - 1
            } else {
                end
            },
            next: newline.map_or(self.bytes.len(), |newline| newline + 1),
        }
    }

    /// The paragraph read, as text; the indentation a literal block after it is further than, if
    /// it ends with `::`.
    fn rst_flush(&mut self, paragraph: &mut Option<(usize, usize, usize)>) -> Option<usize> {
        let (start, end, indent) = paragraph.take()?;
        self.push(start, end, Kind::Prose);
        self.text[start..end]
            .trim_end()
            .ends_with("::")
            .then_some(indent)
    }

    /// Past the block that starts at `at`: its lines, and the blank lines among them, indented
    /// further than `base`.
    fn rst_block_end(&self, mut at: usize, base: usize) -> usize {
        let len = self.bytes.len();
        while at < len {
            let line = self.rst_line(at);
            if !line.blank() && line.indent() <= base {
                return at;
            }
            at = line.next;
        }
        len
    }

    /// Past the paragraph that starts at `at`, to its blank line.
    fn rst_paragraph_end(&self, mut at: usize) -> usize {
        let len = self.bytes.len();
        while at < len {
            let line = self.rst_line(at);
            if line.blank() {
                return at;
            }
            at = line.next;
        }
        len
    }

    /// An explicit markup's block, `.. ` and what follows it: a target, a substitution, a
    /// footnote, a directive or a comment. Where the text goes on.
    fn rst_explicit(&mut self, rst: &Rst, line: Line) -> usize {
        let block_end = self.rst_block_end(line.next, line.indent());
        let rest_start = (line.body + 3).min(line.end);
        let rest = &self.text[rest_start..line.end];
        // `.. _name: url`, `.. __: url`, `.. |name| image:: path`: no text.
        if rest.starts_with('_') || rest.starts_with('|') {
            return block_end;
        }
        // `.. [1] The note.`: the note's text after its label.
        if rest.starts_with('[')
            && let Some(close) = rest.find(']')
        {
            self.push(rest_start + close + 1, line.end, Kind::Prose);
            return line.next;
        }
        let Some((kind, argument)) = Self::rst_directive(rest) else {
            // A comment, and the lines indented under it.
            let end = self.text[..block_end].trim_end().len().max(rest_start);
            self.push(rest_start, end, Kind::Comment);
            return block_end;
        };
        if rst
            .titled
            .iter()
            .any(|titled| titled.eq_ignore_ascii_case(kind))
        {
            self.push(rest_start + argument, line.end, Kind::Prose);
        }
        // Its options, `:caption: The text`, the lines right after it.
        let mut at = line.next;
        while at < block_end {
            let option = self.rst_line(at);
            let body = &self.text[option.body..option.end];
            let Some(value) = Self::rst_field(body).filter(|_| !option.blank()) else {
                break;
            };
            let name = body[1..].split(':').next().unwrap_or_default();
            if rst.options.iter().any(|text| &**text == name) {
                self.push(option.body + value, option.end, Kind::Prose);
            }
            at = option.next;
        }
        if rst
            .prose
            .iter()
            .any(|prose| prose.eq_ignore_ascii_case(kind))
        {
            // Its content is read as the text around it is.
            at
        } else {
            block_end
        }
    }

    /// A directive's type and where its argument starts, if `rest`, what follows `.. `, is one:
    /// `note::`, `code-block:: python`, `py:function:: run()`.
    fn rst_directive(rest: &str) -> Option<(&str, usize)> {
        let marker = rest.find("::")?;
        let kind = &rest[..marker];
        let after = &rest[marker + 2..];
        if kind.is_empty()
            || !kind.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b':' | b'.' | b'+')
            })
            || !(after.is_empty() || after.starts_with([' ', '\t']))
        {
            return None;
        }
        let spaces = after.len() - after.trim_start().len();
        Some((kind, marker + 2 + spaces))
    }

    /// Where a field's value starts in `body`, if it is one: `:param name: what it is`, and not a
    /// role, `:ref:`target``.
    fn rst_field(body: &str) -> Option<usize> {
        let name = body.strip_prefix(':')?;
        let close = name.find(':')?;
        if close == 0 || name[..close].contains('`') {
            return None;
        }
        let after = &name[close + 1..];
        if !(after.is_empty() || after.starts_with([' ', '\t'])) {
            return None;
        }
        let spaces = after.len() - after.trim_start().len();
        Some(1 + close + 1 + spaces)
    }

    /// How far in a list's item's text starts in `body`, past its bullet and the space after it:
    /// `* `, `- `, `1. `, `#. `; 0 for a line that is no item.
    fn rst_bullet(body: &str) -> usize {
        let marker = match body.as_bytes().first() {
            Some(b'*' | b'-' | b'+') => 1,
            Some(b'#') if body[1..].starts_with('.') => 2,
            Some(byte) if byte.is_ascii_digit() => {
                let digits = body.bytes().take_while(u8::is_ascii_digit).count();
                if matches!(body.as_bytes().get(digits), Some(b'.' | b')')) {
                    digits + 1
                } else {
                    return 0;
                }
            }
            _ => return 0,
        };
        let rest = &body[marker..];
        let spaces = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        if spaces == 0 { 0 } else { marker + spaces }
    }

    /// Whether `body` is a title's adornment or a transition: one punctuation character, again.
    fn rst_adornment(body: &str) -> bool {
        let mut chars = body.chars();
        chars.next().is_some_and(|first| {
            first.is_ascii_punctuation() && body.len() >= 2 && chars.all(|c| c == first)
        })
    }

    /// Whether `body` opens a table: a grid's `+-----+`, a simple one's `=====  =====`.
    fn rst_table(body: &str) -> bool {
        if body.starts_with("+-") || body.starts_with("+=") {
            return true;
        }
        let border = |c: char| {
            let run = body.trim_start_matches(c);
            run.len() < body.len()
                && run.starts_with(' ')
                && run.trim_start().starts_with(c)
                && body.chars().all(|other| other == c || other == ' ')
        };
        border('=') || border('-')
    }
}
