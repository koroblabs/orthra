//! The lexer: one pass over a file's bytes, finding its comments, the text of its strings, the
//! names it declares, and what is skipped, by its language's [`Rules`]. Code between them is read
//! a word and a mark at a time, for the brackets and the declarations.

use memchr::memmem;
use orthra_text::{TextRange, TextSize};

mod markup;

use crate::{
    Kind, Languages, Token,
    declare::Declarer,
    rules::{Interpolation, Rules, Starts, StringRule},
};

pub(crate) struct Scanner<'a> {
    text: &'a str,
    bytes: &'a [u8],
    rules: &'a Rules,
    /// Every language, for a region another's rules read; none when scanning one alone.
    languages: Option<&'a Languages>,
    language: u16,
    /// Where `text` starts in the document: a region is scanned as a text of its own.
    base: usize,
    at: usize,
    depth: u32,
    declarer: Declarer<'a>,
    /// A test marker, waiting for its item's `{` and then for the `}` that closes it.
    test: Option<Test>,
    out: &'a mut Vec<Token>,
}

struct Test {
    start: usize,
    /// The depth the marker was read at.
    depth: u32,
    /// Whether its item's body has opened.
    open: bool,
}

impl<'a> Scanner<'a> {
    pub(crate) fn new(
        text: &'a str,
        rules: &'a Rules,
        languages: Option<&'a Languages>,
        language: u16,
        out: &'a mut Vec<Token>,
    ) -> Scanner<'a> {
        Scanner {
            text,
            bytes: text.as_bytes(),
            rules,
            languages,
            language,
            base: 0,
            at: 0,
            depth: 0,
            declarer: Declarer::new(&rules.declare, &rules.words, language),
            test: None,
            out,
        }
    }

    pub(crate) fn run(mut self) {
        if let Some(markup) = &self.rules.markup {
            self.markup(markup);
            return;
        }
        let mut outside = self.rules.outside.is_some();
        while self.at < self.bytes.len() {
            if outside {
                let (end, resume) = self.next_open();
                if let Some(language) = self
                    .rules
                    .outside
                    .as_ref()
                    .and_then(|o| o.language.as_deref())
                {
                    self.region(self.at, end, language);
                }
                self.at = resume;
                outside = false;
                continue;
            }
            let byte = self.bytes[self.at];
            if byte.is_ascii_whitespace() {
                self.at += 1;
                while self.bytes.get(self.at).is_some_and(u8::is_ascii_whitespace) {
                    self.at += 1;
                }
                continue;
            }
            // Most bytes start nothing a rule reads, and are passed without asking one.
            let starts = self.rules.first[usize::from(byte)];
            if starts != 0 {
                if starts & Starts::CLOSE != 0
                    && let Some(rule) = &self.rules.outside
                    && self.text[self.at..].starts_with(&*rule.close)
                {
                    self.at += rule.close.len();
                    outside = true;
                    continue;
                }
                if (starts & Starts::TEST != 0 && self.test_marker())
                    || (starts & Starts::COMMENT != 0 && self.comment())
                    || (starts & Starts::HEREDOC != 0 && self.heredoc())
                    || (starts & Starts::STRING != 0 && self.string())
                    || (starts & Starts::CHAR != 0 && self.character())
                {
                    continue;
                }
            }
            if byte.is_ascii_alphabetic() || byte == b'_' {
                self.word();
                continue;
            }
            let c = self.char_at(self.at);
            if is_word_start(c) {
                self.word();
            } else if byte.is_ascii_digit() {
                self.number();
            } else if Some(c) == self.rules.variable
                && self.text[self.at + 1..].starts_with(is_word_start)
            {
                let start = self.at + 1;
                let end = self.word_end(start);
                self.declarer.word(
                    self.range(start, end),
                    &self.text[start..end],
                    true,
                    self.depth,
                    self.out,
                );
                self.at = end;
            } else {
                self.mark(c);
            }
        }
        if let Some(test) = self.test.take() {
            self.push(test.start, self.bytes.len(), Kind::Test);
        }
        self.declarer.finish(self.out);
    }

    /// Where the text outside the language ends, at its next open, and where the language
    /// starts again after it: the longest open at the earliest place, and not one that `not`
    /// names (`<?xml` beside PHP's `<?`).
    fn next_open(&self) -> (usize, usize) {
        let Some(rule) = &self.rules.outside else {
            return (self.bytes.len(), self.bytes.len());
        };
        let mut from = self.at;
        loop {
            let found = rule
                .open
                .iter()
                .filter_map(|open| {
                    self.text[from..]
                        .find(&**open)
                        .map(|i| (from + i, open.len()))
                })
                .min_by_key(|(at, len)| (*at, std::cmp::Reverse(*len)));
            match found {
                None => return (self.bytes.len(), self.bytes.len()),
                Some((at, _))
                    if rule
                        .not
                        .iter()
                        .any(|not| self.text[at..].starts_with(&**not)) =>
                {
                    from = at + 1;
                }
                Some((at, len)) => return (at, at + len),
            }
        }
    }

    /// The text from `start` to `end`, read by `language`'s rules, if the lexer knows it.
    fn region(&mut self, start: usize, end: usize, language: &str) {
        let Some(languages) = self.languages else {
            return;
        };
        let Some(index) = languages.index(language) else {
            return;
        };
        let Ok(rules) = languages.rules(index) else {
            return;
        };
        if end <= start {
            return;
        }
        let mut inner = Scanner::new(
            &self.text[start..end],
            rules,
            Some(languages),
            u16::try_from(index).unwrap_or(u16::MAX),
            self.out,
        );
        inner.base = self.base + start;
        inner.run();
    }

    fn char_at(&self, at: usize) -> char {
        self.text[at..].chars().next().unwrap_or('\0')
    }

    fn range(&self, start: usize, end: usize) -> TextRange {
        TextRange::new(to_size(self.base + start), to_size(self.base + end))
    }

    fn push(&mut self, start: usize, end: usize, kind: Kind) {
        if end > start {
            self.out.push(Token {
                range: self.range(start, end),
                kind,
                language: self.language,
            });
        }
    }

    /// Whether the character before `at` is a word's: a string's prefix or a raw string's `r`
    /// only opens one at the start of a word.
    fn after_word(&self, at: usize) -> bool {
        self.text[..at].chars().next_back().is_some_and(is_word)
    }

    fn word_end(&self, from: usize) -> usize {
        let mut at = from;
        while let Some(&byte) = self.bytes.get(at) {
            if byte < 0x80 {
                if !(byte.is_ascii_alphanumeric() || byte == b'_') {
                    return at;
                }
                at += 1;
                continue;
            }
            let c = self.char_at(at);
            if !is_word(c) {
                return at;
            }
            at += c.len_utf8();
        }
        at
    }

    fn test_marker(&mut self) -> bool {
        let Some(marker) = self
            .rules
            .tests
            .iter()
            .find(|marker| self.text[self.at..].starts_with(&***marker))
        else {
            return false;
        };
        if self.test.is_none() {
            self.test = Some(Test {
                start: self.at,
                depth: self.depth,
                open: false,
            });
        }
        self.at += marker.len();
        true
    }

    fn comment(&mut self) -> bool {
        let rest = &self.text[self.at..];
        let Some(rule) = self.rules.comments.iter().find(|rule| {
            rest.starts_with(&*rule.open) && !rule.not.iter().any(|not| rest.starts_with(&**not))
        }) else {
            return false;
        };
        let start = self.at;
        let body = start + rule.open.len();
        let end = match &rule.close {
            None => {
                let line = memchr::memchr(b'\n', &self.bytes[body..])
                    .map_or(self.bytes.len(), |i| body + i);
                rule.ends
                    .iter()
                    .filter_map(|end| self.text[body..line].find(&**end).map(|i| body + i))
                    .min()
                    .unwrap_or(line)
            }
            Some(close) => {
                let mut depth = 1usize;
                let mut at = body;
                loop {
                    let rest = &self.bytes[at..];
                    let next_close = memmem::find(rest, close.as_bytes());
                    let next_open = if rule.nested {
                        memmem::find(rest, rule.open.as_bytes())
                    } else {
                        None
                    };
                    match (next_open, next_close) {
                        (Some(open), Some(shut)) if open < shut => {
                            depth += 1;
                            at += open + rule.open.len();
                        }
                        (_, Some(shut)) => {
                            depth -= 1;
                            at += shut + close.len();
                            if depth == 0 {
                                break at;
                            }
                        }
                        (_, None) => break self.bytes.len(),
                    }
                }
            }
        };
        let kind = if rule.doc { Kind::Doc } else { Kind::Comment };
        self.push(start, end, kind);
        self.at = end;
        true
    }

    fn string(&mut self) -> bool {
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
            self.declarer.value(self.out);
            self.at = self.content(rule, content, close);
            if rule.skip {
                let from = to_size(self.base + start);
                self.out
                    .retain(|token| !(token.kind == Kind::String && token.range.start() >= from));
                self.push(start, self.at, Kind::Skip);
            }
            return true;
        }
        false
    }

    /// The text of a string from `from` to its `close`, cut around escapes and interpolations;
    /// where it ends, after the close. Only the bytes that can start one of those are looked at:
    /// the rest is passed by `memchr`.
    fn content(&mut self, rule: &StringRule, from: usize, close: &str) -> usize {
        let raw = rule.raw.is_some();
        let mut piece = from;
        let mut at = from;
        while at < self.bytes.len() {
            let Some(next) = self.next_stop(at, &rule.stops) else {
                break;
            };
            at = next;
            if self.bytes[at..].starts_with(close.as_bytes()) {
                self.push(piece, at, Kind::String);
                return at + close.len();
            }
            let c = self.char_at(at);
            if !raw && Some(c) == rule.escape {
                if !self.is_escape(at, &rule.escapes) {
                    // A backslash and what follows, as written: `'\\d+'` in PHP.
                    at += c.len_utf8();
                    continue;
                }
                self.push(piece, at, Kind::String);
                at = self.escape_end(at);
                piece = at;
                continue;
            }
            if !raw && let Some(end) = self.interpolation(at, &rule.interpolate) {
                self.push(piece, at, Kind::String);
                at = end;
                piece = at;
                continue;
            }
            at += c.len_utf8();
        }
        self.push(piece, self.bytes.len(), Kind::String);
        self.bytes.len()
    }

    /// The next of `stops` at or after `at`.
    fn next_stop(&self, at: usize, stops: &[u8]) -> Option<usize> {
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
    fn escape_end(&self, at: usize) -> usize {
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

    /// Where an interpolation at `at` ends, if one starts there.
    fn interpolation(&self, at: usize, interpolations: &[Interpolation]) -> Option<usize> {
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
                    return Some(end);
                }
                Interpolation::Block(open) => {
                    if !rest.starts_with(&**open) {
                        continue;
                    }
                    return Some(self.balanced(at + open.len(), '{', '}'));
                }
            }
        }
        None
    }

    /// Where the bracket open just before `from` closes, past what strings hold.
    fn balanced(&self, from: usize, open: char, close: char) -> usize {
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

    fn heredoc(&mut self) -> bool {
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
        if quote.is_some() && quote == rule.raw {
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
    fn character(&mut self) -> bool {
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
        self.declarer.value(self.out);
        true
    }

    fn word(&mut self) {
        let start = self.at;
        let end = self.word_end(start);
        self.at = end;
        // A lifetime or a label, `'static`, is no keyword.
        if self.text[..start].ends_with('\'') && !self.rules.chars.is_empty() {
            return;
        }
        let word = &self.text[start..end];
        let rules = self.rules;
        if let Some(rule) = rules
            .words
            .get(word)
            .and_then(|known| known.skip_rule)
            .map(|index| &rules.skips[index])
        {
            let mut at = end;
            at += self.text[at..]
                .chars()
                .take_while(|c| c.is_whitespace() || *c == '!')
                .map(char::len_utf8)
                .sum::<usize>();
            if let Some(open) = rule.args
                && self.text[at..].starts_with(open)
            {
                let close = match open {
                    '(' => ')',
                    '[' => ']',
                    _ => '}',
                };
                let skipped = self.balanced(at + open.len_utf8(), open, close);
                self.push(at, skipped, Kind::Skip);
                self.at = skipped;
                return;
            }
            if let Some(until) = rule.until {
                let stop = self.rules.outside.as_ref().map(|rule| &*rule.close);
                let rest = &self.text[end..];
                let to = rest
                    .find(until)
                    .into_iter()
                    .chain(stop.and_then(|stop| rest.find(stop)))
                    .min()
                    .map_or(self.bytes.len(), |i| end + i);
                self.push(end, to, Kind::Skip);
                self.at = to;
                return;
            }
        }
        self.declarer
            .word(self.range(start, end), word, false, self.depth, self.out);
    }

    fn number(&mut self) {
        self.declarer.value(self.out);
        let mut at = self.at;
        while at < self.bytes.len() {
            let c = self.char_at(at);
            let decimal = c == '.' && self.text[at + 1..].starts_with(|c: char| c.is_ascii_digit());
            if !(is_word(c) || decimal) {
                break;
            }
            at += c.len_utf8();
        }
        self.at = at;
    }

    fn mark(&mut self, c: char) {
        let start = self.at;
        match c {
            '(' | '[' | '{' => {
                self.declarer.open(c, self.depth, self.out);
                if c == '{'
                    && let Some(test) = &mut self.test
                    && !test.open
                    && test.depth == self.depth
                {
                    test.open = true;
                }
                self.depth += 1;
                self.at += 1;
            }
            ')' | ']' | '}' => {
                self.depth = self.depth.saturating_sub(1);
                self.declarer.close(self.depth, self.out);
                self.at += 1;
                if c == '}'
                    && self
                        .test
                        .as_ref()
                        .is_some_and(|test| test.open && test.depth == self.depth)
                    && let Some(test) = self.test.take()
                {
                    self.push(test.start, self.at, Kind::Test);
                }
            }
            ',' | ';' | '#' | '\\' => {
                if c == ';'
                    && self
                        .test
                        .as_ref()
                        .is_some_and(|test| !test.open && test.depth == self.depth)
                    && let Some(test) = self.test.take()
                {
                    self.push(test.start, self.at + 1, Kind::Test);
                }
                self.at += 1;
                self.declarer
                    .mark(&self.text[start..self.at], self.depth, self.out);
            }
            _ if OPERATORS.contains(c) => {
                let end = self.text[start..]
                    .char_indices()
                    .find(|(_, c)| !OPERATORS.contains(*c))
                    .map_or(self.bytes.len(), |(i, _)| start + i);
                self.at = end;
                self.declarer
                    .mark(&self.text[start..end], self.depth, self.out);
            }
            _ => {
                self.at += c.len_utf8();
                self.declarer
                    .mark(&self.text[start..self.at], self.depth, self.out);
            }
        }
    }
}

/// What runs together into one mark: `::`, `->`, `=>`, `==`.
const OPERATORS: &str = "=<>!:&|+-*/%^~?.@";

pub(crate) fn is_word_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

pub(crate) fn is_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

fn to_size(at: usize) -> TextSize {
    TextSize::try_from(at).unwrap_or(TextSize::new(u32::MAX))
}
