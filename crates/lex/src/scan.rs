//! The lexer: one pass over a file's bytes, finding its comments, the text of its strings, the
//! names it declares, and what is skipped, by its language's [`Rules`]. Code between them is read
//! a word and a mark at a time, for the brackets and the declarations.

use orthra_text::{TextRange, TextSize};

mod comment;
mod css;
mod data;
mod heredoc;
mod kept;
mod mark;
mod markup;
mod rst;
mod script;
mod string;
mod tex;
mod word;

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
    /// For a language whose strings are read `inside` some words' brackets: for each bracket open,
    /// the word of [`Rules::callers`] right before it, or [`NO_CALLER`].
    callers: Vec<u16>,
    /// The heredocs opened on the line being read, whose bodies come after it.
    heredocs: Vec<heredoc::Pending>,
    /// Where the last comment ended.
    comment_end: usize,
    /// Where the last line comment that the one right below it would go on with ended, and
    /// whether it is a doc: see `continues` and `joined`.
    run: Option<(usize, bool)>,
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
    /// The text of the string of this rule, after an interpolation: `${name}`; `skip` when its
    /// text is read past, `autoload :Name, "#{__dir__}/name"`.
    String { index: usize, skip: bool },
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
            callers: Vec::new(),
            heredocs: Vec::new(),
            reach: std::cell::Cell::new(0),
            comment_end: 0,
            run: None,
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
        if let Some(rst) = &self.rules.rst {
            self.rst(rst);
            return;
        }
        if let Some(css) = &self.rules.css {
            self.css(css);
            return;
        }
        // The text outside the code is read in one step, to the next open, and no point is kept
        // in it: a scan resumed from a point resumes in the code.
        let mut outside = self.rules.outside.is_some() && !self.inside && self.at == 0;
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
                let lines = self.declarer.reads_lines()
                    || self.track.is_some()
                    || !self.heredocs.is_empty()
                    || self.rules.regex_lines;
                if lines && memchr::memchr(b'\n', &self.bytes[from..self.at]).is_some() {
                    // A comment that ends with one continues nothing: `# ^\\`.
                    let continued =
                        from > 0 && self.bytes[from - 1] == b'\\' && self.comment_end != from;
                    if self.declarer.reads_lines() {
                        // Where the next line starts, and how far in its first word is.
                        let line_start = memchr::memrchr(b'\n', &self.bytes[from..self.at])
                            .map_or(from, |last| from + last + 1);
                        let column = u32::try_from(self.at - line_start).unwrap_or(u32::MAX);
                        // A comment's line, or a preprocessor's, is none to the layout.
                        let line = (!self.comment_at(self.at) && !self.skipped_at(self.at))
                            .then(|| (to_size(self.base + line_start), column));
                        // The line's column and first token were read, which an edit there
                        // changes: no scan resumes from this line's start after one.
                        self.reach.set(self.reach.get().max(self.at + LOOKED_AHEAD));
                        self.declarer.newline(self.depth, continued, line, self.out);
                    }
                    // Ruby's `/` that begins a line opens a regular expression.
                    if self.rules.regex_lines && !continued {
                        self.value_ended = false;
                    }
                    // The end of a line that opened a heredoc: its body is read past, and no
                    // point is kept inside it.
                    if !self.heredocs.is_empty() {
                        self.heredoc_bodies();
                        continue;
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
            // The first token of a block of the layout, which is no comment, sets its column.
            if self.declarer.layout_opening()
                && !self.comment_at(self.at)
                && !self.skipped_at(self.at)
            {
                self.declarer
                    .token(to_size(self.base + self.at), self.depth);
            }
            // F#'s ``parses a flag``: a name written whole, its spaces in it.
            if let Some(quote) = self.rules.quoted.as_deref()
                && self.bytes[self.at..].starts_with(quote.as_bytes())
                && self.quoted_name(quote)
            {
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
            } else if Some(c) == self.rules.variable
                && let Some(special) = self.text[self.at + 1..].chars().next()
                && self.rules.specials.contains(special)
            {
                // `$"`, `$0`: a variable of one character, whose quote opens nothing.
                self.declarer.value(self.depth, self.out);
                self.at += 1 + special.len_utf8();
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

    /// Whether the lexer has rules for `language`, which [`Scanner::region`] reads by.
    fn knows(&self, language: &str) -> bool {
        self.languages
            .and_then(|languages| languages.index(language))
            .is_some()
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

    /// The name at `self.at` written between two `quote`s on one line, read as a word: whether
    /// one is there.
    fn quoted_name(&mut self, quote: &str) -> bool {
        let start = self.at + quote.len();
        let line =
            memchr::memchr(b'\n', &self.bytes[start..]).map_or(self.bytes.len(), |i| start + i);
        let Some(close) = memchr::memmem::find(&self.bytes[start..line], quote.as_bytes()) else {
            return false;
        };
        let end = start + close;
        // Its closing quotes in the name's range: `parses``.
        self.declarer.word(
            self.range(start, end + quote.len()),
            &self.text[start..end],
            false,
            self.depth,
            false,
            true,
            self.out,
        );
        self.value_ended = true;
        self.at = end + quote.len();
        true
    }

    /// Whether a comment opens at `at`.
    fn comment_at(&self, at: usize) -> bool {
        let rest = &self.bytes[at..];
        self.rules
            .comments
            .iter()
            .any(|rule| rest.starts_with(rule.open.as_bytes()))
    }

    /// Whether a string the rules read past opens at `at`: a preprocessor's line, a pragma.
    fn skipped_at(&self, at: usize) -> bool {
        let rest = &self.bytes[at..];
        self.rules
            .strings
            .iter()
            .any(|rule| rule.skip && rest.starts_with(rule.open.as_bytes()))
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
                    // `empty?`, `merge!`: an ending ends the name, and is none before a `=`,
                    // `a!=b`.
                    if at > from
                        && self.rules.endings.as_bytes().contains(&byte)
                        && self.bytes.get(at + 1) != Some(&b'=')
                    {
                        return at + 1;
                    }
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
}

/// How far past a line's first character a newline looks, for what begins the line: a comment's
/// or a skipped string's open, the column the layout reads.
const LOOKED_AHEAD: usize = 16;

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
