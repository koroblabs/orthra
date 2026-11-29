//! The lexer: one pass over a file's bytes, finding its comments, the text of its strings, the
//! names it declares, and what is skipped, by its language's [`Rules`]. Code between them is read
//! a word and a mark at a time, for the brackets and the declarations.

use orthra_text::{TextRange, TextSize};

mod comment;
mod css;
mod data;
mod kept;
mod markup;
mod script;
mod string;
mod tex;

pub use kept::Lexed;

use crate::{
    Kind, Languages, Token,
    declare::Declarer,
    rules::{Rules, Starts},
};

/// A scan of one text: `'r` the rules it reads by, which what it keeps of a document lives as long
/// as, and `'t` the text and the tokens it adds to.
pub(crate) struct Scanner<'r, 't> {
    text: &'t str,
    bytes: &'t [u8],
    rules: &'r Rules,
    /// Every language, for a region another's rules read; none when scanning one alone.
    languages: Option<&'r Languages>,
    language: u16,
    /// Where `text` starts in the document: a region is scanned as a text of its own.
    base: usize,
    /// The text starts inside the language's code, as a template's `{{ ... }}` does.
    inside: bool,
    at: usize,
    depth: u32,
    declarer: Declarer<'r>,
    /// A test marker, waiting for its item's `{` and then for the `}` that closes it.
    test: Option<Test>,
    /// Where a string a skip rule names starts: `from "./path"`.
    skip_at: Option<usize>,
    /// Whether what was read last ends a value: a `/` after it divides, and a `<` compares.
    value_ended: bool,
    /// What the code being read is inside, innermost last: an interpolation's string, a JSX
    /// element, each resumed when the bracket that opened the code closes.
    suspended: Vec<Suspended>,
    /// For an incremental scan: the points it keeps, and the old scan it may meet again.
    track: Option<kept::Track<'r>>,
    /// For a data format: a key may begin at the next token, and where the line it is on began.
    key_at: bool,
    line_at: usize,
    /// For a data format: the brackets of the flows open, innermost last, `[` or `{`.
    flows: Vec<u8>,
    /// For a language of `strays`: the brackets open, innermost last, so that a closing bracket
    /// that closes none of them is known for a mark.
    brackets: Vec<u8>,
    /// Where the last comment ended.
    comment_end: usize,
    /// The run of comments last looked past for what follows it, from where to where, and
    /// whether it is a doc: each comment of the run is, or none.
    doc_run: Option<(usize, usize, bool)>,
    /// How far the scan has looked, past where it is: a bare value reads the lines after it to
    /// see whether they go on with it, and a point there cannot be resumed from after an edit to
    /// them.
    reach: std::cell::Cell<usize>,
    out: &'t mut Vec<Token>,
}

/// Code inside something that is not code, which resumes when its bracket closes.
#[derive(Clone, PartialEq)]
pub(super) struct Suspended {
    /// The depth outside the code's bracket.
    depth: u32,
    /// For a language of `strays`: how many brackets were open when the code began, the ones
    /// opened in it and never closed, `${default-[}`, dropped when it ends.
    brackets: usize,
    close: char,
    resume: Resume,
}

#[derive(Clone, PartialEq)]
pub(super) enum Resume {
    /// The text of the string of this rule, after an interpolation: `${name}`.
    String(usize),
    /// A JSX tag's attributes, inside this many elements: `<a href={url}>`.
    Attributes(u32),
    /// A JSX element's children, inside this many elements: `<p>Hello, {name}</p>`.
    Children(u32),
}

#[derive(Clone, PartialEq)]
struct Test {
    start: usize,
    /// The depth the marker was read at.
    depth: u32,
    /// Whether its item's body has opened.
    open: bool,
}

impl<'r, 't> Scanner<'r, 't> {
    pub(crate) fn new(
        text: &'t str,
        rules: &'r Rules,
        languages: Option<&'r Languages>,
        language: u16,
        out: &'t mut Vec<Token>,
    ) -> Scanner<'r, 't> {
        Scanner {
            text,
            bytes: text.as_bytes(),
            rules,
            languages,
            language,
            base: 0,
            inside: false,
            at: 0,
            depth: 0,
            declarer: Declarer::new(&rules.declare, &rules.words, language),
            test: None,
            skip_at: None,
            value_ended: false,
            suspended: Vec::new(),
            track: None,
            key_at: true,
            line_at: 0,
            flows: Vec::new(),
            brackets: Vec::new(),
            reach: std::cell::Cell::new(0),
            comment_end: 0,
            doc_run: None,
            out,
        }
    }

    pub(crate) fn run(mut self) {
        self.read();
    }

    /// [`Scanner::run`], for an incremental scan: what it kept, and where it met the old scan.
    pub(crate) fn run_kept(mut self) -> Option<kept::Track<'r>> {
        self.read();
        self.track.take()
    }

    fn read(&mut self) {
        if let Some(markup) = &self.rules.markup {
            self.markup(markup);
            return;
        }
        if let Some(tex) = &self.rules.tex {
            self.tex(tex);
            return;
        }
        if let Some(css) = &self.rules.css {
            self.css(css);
            return;
        }
        let mut outside = self.rules.outside.is_some() && !self.inside;
        while self.at < self.bytes.len() {
            if outside {
                let (end, resume) = self.next_open();
                if let Some(language) = self
                    .rules
                    .outside
                    .as_ref()
                    .and_then(|o| o.language.as_deref())
                {
                    self.region(self.at, end, language, false);
                }
                self.at = resume;
                outside = false;
                continue;
            }
            let byte = self.bytes[self.at];
            if byte.is_ascii_whitespace() {
                let from = self.at;
                self.at += 1;
                while self.bytes.get(self.at).is_some_and(u8::is_ascii_whitespace) {
                    self.at += 1;
                }
                if self.rules.keys.is_some()
                    && let Some(last) = memchr::memrchr(b'\n', &self.bytes[from..self.at])
                {
                    self.key_at = true;
                    self.line_at = from + last + 1;
                }
                let lines = self.declarer.reads_lines() || self.track.is_some();
                if lines && memchr::memchr(b'\n', &self.bytes[from..self.at]).is_some() {
                    if self.declarer.reads_lines() {
                        // A comment that ends with one continues nothing: `# ^\\`.
                        let continued =
                            from > 0 && self.bytes[from - 1] == b'\\' && self.comment_end != from;
                        self.declarer.newline(self.depth, continued, self.out);
                    }
                    // A line's start: a point kept, or the old scan met, whose tokens follow.
                    if self.at < self.bytes.len() && self.point() {
                        return;
                    }
                }
                continue;
            }
            // A data format's key, where one may begin.
            if std::mem::take(&mut self.key_at) {
                let rules = self.rules;
                if let Some(keys) = &rules.keys
                    && self.key(keys)
                {
                    continue;
                }
            }
            // `\"`, `\(`: an escaped character, a value that opens nothing. A `\` that ends its
            // line continues it, and is read as a mark.
            if self.rules.escape == Some(byte)
                && let Some(next) = self.text[self.at + 1..].chars().next()
                && !matches!(next, '\n' | '\r')
            {
                self.declarer.value(self.depth, self.out);
                self.value_ended = true;
                self.at += 1 + next.len_utf8();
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
                    || (starts & Starts::REGEX != 0 && !self.value_ended && self.regex())
                    || (starts & Starts::HEREDOC != 0 && self.heredoc())
                    || (starts & Starts::STRING != 0 && self.string())
                    || (starts & Starts::CHAR != 0 && self.character())
                    || (starts & Starts::JSX != 0 && !self.value_ended && self.jsx())
                {
                    continue;
                }
            }
            if self.rules.names(byte) && !byte.is_ascii_digit() {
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
                    false,
                    false,
                    self.out,
                );
                self.at = end;
                self.value_ended = true;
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

    /// The text from `start` to `end`, read by `language`'s rules, if the lexer knows it; from
    /// inside its code, when `inside`.
    fn region(&mut self, start: usize, end: usize, language: &str, inside: bool) {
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
        inner.inside = inside;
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
    /// Whether what starts at `at`, inside a run of marks, is no mark: a comment, a regular
    /// expression or JSX.
    fn opens_after_mark(&self, at: usize) -> bool {
        let byte = self.bytes[at];
        let starts = self.rules.first[usize::from(byte)];
        (starts & Starts::COMMENT != 0 && {
            let rest = &self.text[at..];
            self.rules
                .comments
                .iter()
                .any(|rule| rest.starts_with(&*rule.open))
        }) || (starts & (Starts::REGEX | Starts::JSX) != 0
            && self.bytes.get(at + 1).is_some_and(|next| *next != b'='))
    }

    /// Whether a string that does not interpolate opens at `at`.
    fn plain_string_at(&self, at: usize) -> bool {
        self.rules.openers.iter().any(|(opener, index, _)| {
            self.bytes[at..].starts_with(opener.as_bytes())
                && self.rules.strings[*index].interpolate.is_empty()
        })
    }

    fn after_word(&self, at: usize) -> bool {
        self.text[..at].chars().next_back().is_some_and(is_word)
    }

    fn word_end(&self, from: usize) -> usize {
        let mut at = from;
        while let Some(&byte) = self.bytes.get(at) {
            if byte < 0x80 {
                if !self.rules.names(byte) {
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
                (&*rule.word == "*"
                    || !(self.text[end..].starts_with(['.', ':'])
                        || self.text[..start].ends_with('.')))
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
    fn skip_end(&self, from: usize, until: char, line: bool) -> usize {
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

    fn number(&mut self) {
        self.declarer.value(self.depth, self.out);
        self.value_ended = true;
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
                self.value_ended = false;
                self.key_at = c != '(' && self.rules.keys.is_some();
                if self.rules.keys.is_some() {
                    self.flows.push(c as u8);
                }
                if self.rules.strays {
                    self.brackets.push(c as u8);
                }
                // Right after a name, as a call's `(` is: `swap(*a, *b)`, not `int (*handler)`.
                let tight = start > 0 && self.rules.names(self.bytes[start - 1]);
                self.declarer.open(c, self.depth, tight, self.out);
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
                // `start) run=1 ;;`: a case pattern's `)`, which closes nothing, is a mark.
                if self.rules.strays {
                    let open = match c {
                        ')' => b'(',
                        ']' => b'[',
                        _ => b'{',
                    };
                    // An interpolation's bracket closes its code, and was never pushed.
                    let closes_code = self.suspended.last().is_some_and(|suspended| {
                        self.depth.checked_sub(1) == Some(suspended.depth) && suspended.close == c
                    });
                    if !closes_code {
                        match self.brackets.iter().rposition(|byte| *byte == open) {
                            // Brackets opened after its own and never closed are dropped with it.
                            Some(at) => {
                                let unclosed = (self.brackets.len() - at - 1) as u32;
                                self.depth = self.depth.saturating_sub(unclosed);
                                self.brackets.truncate(at);
                            }
                            None => {
                                self.at += 1;
                                self.value_ended = false;
                                self.declarer.mark(
                                    &self.text[start..self.at],
                                    self.depth,
                                    false,
                                    self.out,
                                );
                                return;
                            }
                        }
                    }
                }
                self.depth = self.depth.saturating_sub(1);
                self.flows.pop();
                if self
                    .suspended
                    .last()
                    .is_some_and(|suspended| suspended.depth == self.depth && suspended.close == c)
                {
                    self.at += 1;
                    if let Some(suspended) = self.suspended.pop() {
                        self.brackets.truncate(suspended.brackets);
                        self.resume(suspended.resume);
                    }
                    return;
                }
                self.declarer.close(c, self.depth, self.out);
                self.at += 1;
                // A block's `}` ends a statement, after which a `/` opens a regular expression.
                self.value_ended = c != '}';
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
            // A line a `\\` continues, in a language whose newlines end statements: the newline
            // is a space, and the `\\` no mark.
            '\\' if self
                .rules
                .declare
                .statements
                .as_ref()
                .is_some_and(|statements| statements.ends == crate::rules::Ends::Lines)
                && self.text[start + 1..]
                    .trim_start_matches('\r')
                    .starts_with('\n') =>
            {
                self.at += 1;
            }
            ',' | ';' | '#' | '\\' => {
                self.key_at = c == ',' && self.rules.keys.is_some();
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
                self.value_ended = false;
                self.declarer
                    .mark(&self.text[start..self.at], self.depth, false, self.out);
            }
            _ if self.spec(c) => {}
            _ if OPERATORS.contains(c) => {
                // A mark ends before what opens a comment, `!// why`, a regular expression,
                // `=/x/`, or JSX, `&&<p>`.
                let end = self.text[start..]
                    .char_indices()
                    .find(|&(i, c)| {
                        !OPERATORS.contains(c) || (i > 0 && self.opens_after_mark(start + i))
                    })
                    .map_or(self.bytes.len(), |(i, _)| start + i);
                self.at = end;
                self.value_ended = false;
                // Written against what comes before, `Map<`, a `<` opens generics; spaced, `a < b`,
                // it compares.
                let tight = start > 0 && !self.bytes[start - 1].is_ascii_whitespace();
                self.declarer
                    .mark(&self.text[start..end], self.depth, tight, self.out);
            }
            _ => {
                self.at += c.len_utf8();
                self.value_ended = false;
                self.declarer
                    .mark(&self.text[start..self.at], self.depth, false, self.out);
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
