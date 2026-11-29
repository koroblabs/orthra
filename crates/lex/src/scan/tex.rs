//! TeX and LaTeX: text is prose, cut at what is not text. A `%` begins a comment; a command's
//! name, `\section`, is read past, and so are its options, `[ht]`; a command of `skip` is read past
//! with its arguments, `\label{sec:intro}`, `\cite{knuth84}`, one of `first` with its first,
//! `\href{https://...}{the text}`, and any other's arguments are text, `\emph{this}`. Math, `$x$`,
//! `\[ ... \]`, and an environment of `environments`, `verbatim` or `equation`, are no text; nor is
//! `\verb|...|`. A word an accent or a hyphenation point is written in, `Schr\"odinger`, `hy\-phen`,
//! is read past whole, as its letters are not the word's.

use super::Scanner;
use crate::{Kind, rules::Tex};

/// What the text is cut at: a command, a comment, math, a group, a non-breaking space, a table's
/// column.
const STOPS: &[u8] = b"\\%${}~&";

/// The control symbols that write an accent on the letter after them: `\'e`, `\"o`, `\^{i}`.
const ACCENTS: &[u8] = b"'`^\"~=.";

impl Scanner<'_, '_> {
    pub(super) fn tex(&mut self, tex: &Tex) {
        self.tex_run(tex, 0, self.bytes.len(), Kind::Prose);
    }

    /// The text from `from` to `to`, of `kind`: a document's prose, or a comment's, in which a
    /// command commented out, `%\newcommand{\defeq}`, is read past as in the text.
    fn tex_run(&mut self, tex: &Tex, from: usize, to: usize, kind: Kind) {
        let len = to;
        let mut text = from;
        let mut at = from;
        while at < len {
            let Some(next) = self.bytes[at..len].iter().position(|b| STOPS.contains(b)) else {
                break;
            };
            at += next;
            match self.bytes[at] {
                b'%' if kind == Kind::Prose => {
                    self.push(text, at, kind);
                    let end = memchr::memchr(b'\n', &self.bytes[at..len]).map_or(len, |i| at + i);
                    self.tex_run(tex, at, end, Kind::Comment);
                    at = end;
                }
                b'%' => at += 1,
                b'$' => {
                    self.push(text, at, kind);
                    let close = if self.bytes[at..].starts_with(b"$$") {
                        "$$"
                    } else {
                        "$"
                    };
                    at = self.past(at + close.len(), close).min(len);
                }
                b'\\' => {
                    let (end, skipped) = self.command(tex, at, text, kind);
                    if !skipped {
                        // `\emph{` and the like: the command is no text, and what follows is.
                        self.push(text, at, kind);
                    }
                    at = end.min(len);
                }
                // `{`, `}`, `~`, `&`: no part of a word.
                _ => {
                    self.push(text, at, kind);
                    at += 1;
                }
            }
            text = at;
        }
        self.push(text, len, kind);
    }

    /// The command at `at`, its text since `text`: where the scan goes on, and whether the text
    /// before it was taken care of here (pushed, or dropped with a word read past).
    fn command(&mut self, tex: &Tex, at: usize, text: usize, kind: Kind) -> (usize, bool) {
        let len = self.bytes.len();
        let name = at + 1;
        let Some(&first) = self.bytes.get(name) else {
            return (len, false);
        };
        // A name holds a `@` as a package's macros write it: `\@ifnextchar`, `\prd@parens`.
        let named = |byte: &u8| byte.is_ascii_alphabetic() || *byte == b'@';
        if !named(&first) {
            return match first {
                // `\[ ... \]`, `\( ... \)`: math.
                b'[' => {
                    self.push(text, at, kind);
                    (self.past(name + 1, "\\]"), true)
                }
                b'(' => {
                    self.push(text, at, kind);
                    (self.past(name + 1, "\\)"), true)
                }
                // `Schr\"odinger`, `hy\-phen`: the word is read past whole.
                b'-' => (self.word_past(at, text, kind), true),
                _ if ACCENTS.contains(&first) && self.letter_follows(name + 1) => {
                    (self.word_past(at, text, kind), true)
                }
                // `\\[2mm]`: a line break, and its space.
                b'\\' => (self.options(name + 1), false),
                // `\%`, `\&`, `\_`, `\,`: a character, no part of a word.
                _ => (name + 1, false),
            };
        }
        let end = name + self.bytes[name..].iter().take_while(|b| named(b)).count();
        let end = end + usize::from(self.bytes.get(end) == Some(&b'*'));
        let command = &self.text[name..end];
        if command == "verb" {
            // `\verb|code|`: up to the delimiter again.
            self.push(text, at, kind);
            let Some(&delimiter) = self.bytes.get(end) else {
                return (len, true);
            };
            let close =
                memchr::memchr(delimiter, &self.bytes[end + 1..]).map_or(len, |i| end + 2 + i);
            return (close, true);
        }
        if command == "begin" {
            // `\begin{verbatim}`: an environment whose body is no text.
            if let Some((environment, after)) = self.group(end)
                && tex
                    .environments
                    .iter()
                    .any(|e| **e == self.text[environment.0..environment.1])
            {
                self.push(text, at, kind);
                let close = format!("\\end{{{}}}", &self.text[environment.0..environment.1]);
                return (self.past(after, &close), true);
            }
        }
        if tex.skip.iter().any(|skip| &**skip == command) {
            // `\label{sec:intro}`, `\begin{figure}[ht]`: its options and arguments are no text.
            self.push(text, at, kind);
            return (self.arguments(end, usize::MAX), true);
        }
        if tex.first.iter().any(|first| &**first == command) {
            // `\href{https://...}{the text}`: its first argument is no text, the rest is.
            self.push(text, at, kind);
            return (self.arguments(end, 1), true);
        }
        (self.options(end), false)
    }

    /// Past `close`, from `from`, or the end.
    fn past(&self, from: usize, close: &str) -> usize {
        memchr::memmem::find(&self.bytes[from.min(self.bytes.len())..], close.as_bytes())
            .map_or(self.bytes.len(), |i| from + i + close.len())
    }

    /// Past the options right after `from`, `[ht]`, as many as are written.
    fn options(&self, mut from: usize) -> usize {
        while self.bytes.get(from) == Some(&b'[') {
            from = self.balanced(from + 1, '[', ']');
        }
        from
    }

    /// Past the options and up to `count` braced arguments right after `from`.
    fn arguments(&self, mut from: usize, count: usize) -> usize {
        let mut read = 0;
        loop {
            from = self.options(from);
            if read == count || self.bytes.get(from) != Some(&b'{') {
                return from;
            }
            from = self.balanced(from + 1, '{', '}');
            read += 1;
        }
    }

    /// The braced group right after `from`: what it holds, and where it ends.
    fn group(&self, from: usize) -> Option<((usize, usize), usize)> {
        if self.bytes.get(from) != Some(&b'{') {
            return None;
        }
        let end = self.balanced(from + 1, '{', '}');
        Some(((from + 1, end.saturating_sub(1)), end))
    }

    /// Whether a letter, or a group holding one, follows `at`: `\'e`, `\"{o}`.
    fn letter_follows(&self, at: usize) -> bool {
        match self.bytes.get(at) {
            Some(b'{') => self.bytes.get(at + 1).is_some_and(u8::is_ascii_alphabetic),
            Some(byte) => byte.is_ascii_alphabetic(),
            None => false,
        }
    }

    /// The word that the control symbol at `at` is written in, read past whole: the text before
    /// the word, since `text`, is pushed, and the scan goes on after the word.
    fn word_past(&mut self, at: usize, text: usize, kind: Kind) -> usize {
        let start = text.max(
            self.text[..at]
                .rfind(|c: char| !(c.is_alphabetic() || c == '\\' || c == '{' || c == '}'))
                .map_or(0, |i| i + self.char_at(i).len_utf8()),
        );
        self.push(text, start, kind);
        let mut end = at + 2;
        while let Some(&byte) = self.bytes.get(end) {
            let c = self.char_at(end);
            if c.is_alphabetic() || byte == b'{' || byte == b'}' {
                end += c.len_utf8();
            } else if byte == b'\\'
                && self
                    .bytes
                    .get(end + 1)
                    .is_some_and(|b| ACCENTS.contains(b) || *b == b'-')
            {
                end += 2;
            } else {
                break;
            }
        }
        end
    }
}
