//! What a script language writes inside its code that is not code: a regular expression, read
//! past, and JSX, whose text between tags is prose and whose `{...}` is code again.

use super::{Resume, Scanner, Suspended, is_word};
use crate::Kind;

/// Where a JSX element is being read.
#[derive(Clone, Copy)]
enum Jsx {
    /// A tag's name, after its `<`.
    Name,
    /// A tag's attributes, up to its `>` or `/>`.
    Attributes,
    /// An element's children, up to the tag that closes it.
    Children,
}

impl Scanner<'_, '_> {
    /// A regular expression at `self.at`, its `/`, read past to its flags. One that does not close
    /// on its line is no regular expression, and the `/` divides.
    pub(super) fn regex(&mut self) -> bool {
        let mut at = self.at + 1;
        let mut class = false;
        let lines = self.rules.regex_lines;
        loop {
            match self.bytes.get(at) {
                // Looked for over lines, its close is looked for to the end: an edit that writes
                // one reads it again from here.
                None if lines => {
                    self.reach.set(self.reach.get().max(self.bytes.len()));
                    return false;
                }
                None => return false,
                Some(b'\n') if !lines => return false,
                Some(b'\\') => at += 2,
                Some(b'[') => {
                    class = true;
                    at += 1;
                }
                Some(b']') => {
                    class = false;
                    at += 1;
                }
                Some(b'/') if !class => break,
                Some(_) => at += 1,
            }
        }
        at += 1;
        while self.bytes.get(at).is_some_and(u8::is_ascii_alphabetic) {
            at += 1;
        }
        self.at = at.min(self.bytes.len());
        self.declarer.value(self.depth, self.out);
        self.value_ended = true;
        true
    }

    /// A JSX element at `self.at`, its `<`. A `<T,>` or `<T extends U>` is a generic's, not one.
    pub(super) fn jsx(&mut self) -> bool {
        let after = self.at + 1;
        match self.bytes.get(after) {
            Some(b'>') => {}
            Some(byte) if byte.is_ascii_alphabetic() || *byte == b'_' || *byte == b'$' => {
                let name = self.name_end(after);
                let rest = self.text[name..].trim_start();
                if rest.starts_with(',') || rest.starts_with("extends ") {
                    return false;
                }
            }
            _ => return false,
        }
        self.declarer.value(self.depth, self.out);
        self.at = after;
        self.jsx_run(Jsx::Name, 0);
        true
    }

    /// Where a JSX name from `from` ends: `div`, `my-element`, `Menu.Item`, `svg:rect`.
    fn name_end(&self, from: usize) -> usize {
        let mut at = from;
        while let Some(&byte) = self.bytes.get(at) {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$' | b'-' | b'.' | b':') {
                at += 1;
            } else if byte >= 0x80 && is_word(self.char_at(at)) {
                at += self.char_at(at).len_utf8();
            } else {
                break;
            }
        }
        at
    }

    pub(super) fn resume(&mut self, resume: Resume) {
        // The code in the brackets was a value, and nothing after it is the code's.
        self.declarer.value(self.depth, self.out);
        match resume {
            Resume::String { index, skip } => {
                let rules = self.rules;
                self.at = self.content(index, self.at, &rules.strings[index].close, skip);
            }
            Resume::Attributes(nesting) => self.jsx_run(Jsx::Attributes, nesting),
            Resume::Children(nesting) => self.jsx_run(Jsx::Children, nesting),
        }
    }

    /// Code in `{...}`, read as code until its `}`, when JSX resumes where it was.
    fn jsx_code(&mut self, resume: Resume) {
        self.suspended.push(Suspended {
            depth: self.depth,
            brackets: self.brackets.len(),
            close: '}',
            resume,
        });
        self.depth += 1;
        self.at += 1;
        self.value_ended = false;
    }

    /// JSX from `self.at`, in state `state` inside `nesting` elements, up to the end of its
    /// outermost element or the next `{` of code.
    fn jsx_run(&mut self, mut state: Jsx, mut nesting: u32) {
        loop {
            match state {
                Jsx::Name => {
                    self.at = self.name_end(self.at);
                    // A component's type arguments: `<Segmented<Security> value={security}>`.
                    if self.bytes.get(self.at) == Some(&b'<') {
                        self.at = self.angle_end(self.at);
                    }
                    state = Jsx::Attributes;
                }
                Jsx::Attributes => {
                    while self.bytes.get(self.at).is_some_and(u8::is_ascii_whitespace) {
                        self.at += 1;
                    }
                    let Some(&byte) = self.bytes.get(self.at) else {
                        return;
                    };
                    match byte {
                        b'/' if self.bytes.get(self.at + 1) == Some(&b'>') => {
                            self.at += 2;
                            if nesting == 0 {
                                return self.jsx_done();
                            }
                            state = Jsx::Children;
                        }
                        b'>' => {
                            self.at += 1;
                            nesting += 1;
                            state = Jsx::Children;
                        }
                        b'{' => return self.jsx_code(Resume::Attributes(nesting)),
                        b'"' | b'\'' => self.jsx_string(byte),
                        // A comment between attributes.
                        b'/' if self.comment() => {}
                        b'=' => self.at += 1,
                        _ if byte.is_ascii_alphabetic() || byte == b'_' => {
                            self.at = self.name_end(self.at);
                        }
                        _ => self.at += self.char_at(self.at).len_utf8(),
                    }
                }
                Jsx::Children => {
                    let from = self.at;
                    let stop = memchr::memchr3(b'<', b'{', b'&', &self.bytes[from..])
                        .map_or(self.bytes.len(), |i| from + i);
                    // The text up to a `}` or `>` that is no part of it either.
                    let end = memchr::memchr2(b'}', b'>', &self.bytes[from..stop])
                        .map_or(stop, |i| from + i);
                    self.push(from, end, Kind::String);
                    self.at = end;
                    let Some(&byte) = self.bytes.get(end) else {
                        return;
                    };
                    match byte {
                        b'{' => return self.jsx_code(Resume::Children(nesting)),
                        b'&' => self.at = self.entity_end(end),
                        b'<' if self.bytes.get(end + 1) == Some(&b'/') => {
                            self.at = memchr::memchr(b'>', &self.bytes[end..])
                                .map_or(self.bytes.len(), |i| end + i + 1);
                            nesting = nesting.saturating_sub(1);
                            if nesting == 0 {
                                return self.jsx_done();
                            }
                        }
                        b'<' if self.bytes.get(end + 1).is_some_and(|byte| {
                            byte.is_ascii_alphabetic() || matches!(byte, b'_' | b'$' | b'>')
                        }) =>
                        {
                            self.at = end + 1;
                            state = Jsx::Name;
                        }
                        _ => self.at = end + 1,
                    }
                }
            }
        }
    }

    /// Where the `<...>` at `at` closes, past the brackets nested in it.
    fn angle_end(&self, at: usize) -> usize {
        let mut depth = 0u32;
        for (i, byte) in self.bytes[at..].iter().enumerate() {
            match byte {
                b'<' => depth += 1,
                b'>' => {
                    depth -= 1;
                    if depth == 0 {
                        return at + i + 1;
                    }
                }
                b'\n' | b'{' | b'}' => return at + i,
                _ => {}
            }
        }
        self.bytes.len()
    }

    fn jsx_done(&mut self) {
        self.declarer.value(self.depth, self.out);
        self.value_ended = true;
    }

    /// An attribute's string, at its quote: no escapes, and cut around character references.
    fn jsx_string(&mut self, quote: u8) {
        let mut piece = self.at + 1;
        let mut at = piece;
        while let Some(&byte) = self.bytes.get(at) {
            if byte == quote {
                self.push(piece, at, Kind::String);
                self.at = at + 1;
                return;
            }
            if byte == b'&'
                && self
                    .bytes
                    .get(at + 1)
                    .is_some_and(|next| next.is_ascii_alphabetic() || *next == b'#')
            {
                self.push(piece, at, Kind::String);
                at = self.entity_end(at);
                piece = at;
                continue;
            }
            at += 1;
        }
        self.push(piece, self.bytes.len(), Kind::String);
        self.at = self.bytes.len();
    }

    /// Where a character reference at `at`, `&amp;` or `&#8212;`, ends; just past its `&` when it
    /// is none.
    fn entity_end(&self, at: usize) -> usize {
        let body = at + 1;
        let len = self.bytes[body..]
            .iter()
            .take(32)
            .take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'#')
            .count();
        if len > 0 && self.bytes.get(body + len) == Some(&b';') {
            body + len + 1
        } else {
            body
        }
    }
}
