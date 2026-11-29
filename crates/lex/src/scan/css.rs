//! A stylesheet, CSS's, SCSS's or LESS's: what it declares, the classes, ids and keyframes its
//! selectors name, its custom properties, variables and mixins; a property's name, held to known
//! typos, `widht`; the text of a `content:`; and its comments. A selector, a property's value, a
//! `url()`, a font's name are somebody else's, or no words, and are read past.
//!
//! An item of a block is a declaration, `color: red;`, unless a `{` comes before its `;` or the
//! block's `}`: then it is a nested rule, `a:hover {`, as SCSS, LESS and CSS's nesting write it.

use super::Scanner;
use crate::{Kind, rules::Css};

impl Scanner<'_, '_> {
    pub(super) fn css(&mut self, css: &Css) {
        let len = self.bytes.len();
        let mut at = 0;
        while at < len {
            at = self.css_blank(at);
            if at >= len {
                break;
            }
            match self.bytes[at] {
                b'}' | b';' | b'{' => at += 1,
                b'@' => at = self.css_at_rule(css, at),
                _ => {
                    let end = self.css_item_end(at);
                    if self.bytes.get(end) == Some(&b'{') {
                        self.css_selector(css, at, end);
                        at = end + 1;
                    } else {
                        at = self.css_declaration(css, at, end);
                    }
                }
            }
        }
    }

    /// Past spaces and comments from `at`, the comments pushed.
    fn css_blank(&mut self, mut at: usize) -> usize {
        loop {
            while self.bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
                at += 1;
            }
            match self.css_comment(at) {
                Some(end) => at = end,
                None => return at,
            }
        }
    }

    /// The comment at `at`, pushed: where it ends.
    fn css_comment(&mut self, at: usize) -> Option<usize> {
        let rest = &self.text[at..];
        let rule = self
            .rules
            .comments
            .iter()
            .find(|rule| rest.starts_with(&*rule.open))?;
        let body = at + rule.open.len();
        let end = match &rule.close {
            Some(close) => memchr::memmem::find(&self.bytes[body..], close.as_bytes())
                .map_or(self.bytes.len(), |i| body + i + close.len()),
            None => {
                memchr::memchr(b'\n', &self.bytes[body..]).map_or(self.bytes.len(), |i| body + i)
            }
        };
        self.push(at, end, Kind::Comment);
        Some(end)
    }

    /// Where the item from `at` ends: at the first `{`, `;` or `}` outside brackets, strings and
    /// comments, or the end.
    fn css_item_end(&self, from: usize) -> usize {
        let mut depth = 0usize;
        let mut at = from;
        while let Some(&byte) = self.bytes.get(at) {
            match byte {
                b'"' | b'\'' => at = self.css_string_end(at),
                b'(' | b'[' => {
                    depth += 1;
                    at += 1;
                }
                b')' | b']' => {
                    depth = depth.saturating_sub(1);
                    at += 1;
                }
                // `#{$name}`, `@{name}`: an interpolation's brace is no block's.
                b'{' if at > from && matches!(self.bytes[at - 1], b'#' | b'@') => {
                    at = self.balanced(at + 1, '{', '}');
                }
                b'{' | b';' | b'}' if depth == 0 => return at,
                b'/' if self.text[at..].starts_with("/*") => {
                    at = memchr::memmem::find(&self.bytes[at + 2..], b"*/")
                        .map_or(self.bytes.len(), |i| at + 4 + i);
                }
                _ => at += 1,
            }
        }
        self.bytes.len()
    }

    /// Past the string at `at`, its escapes included.
    fn css_string_end(&self, at: usize) -> usize {
        let quote = self.bytes[at];
        let mut i = at + 1;
        while let Some(&byte) = self.bytes.get(i) {
            if byte == b'\\' {
                i += 2;
            } else if byte == quote || byte == b'\n' {
                return i + 1;
            } else {
                i += 1;
            }
        }
        self.bytes.len()
    }

    /// The name at `at`: letters, digits, `-` and `_`, and what a backslash escapes.
    fn css_name_end(&self, mut at: usize) -> usize {
        while let Some(&byte) = self.bytes.get(at) {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_') || byte >= 0x80 {
                at += 1;
            } else if byte == b'\\' && at + 1 < self.bytes.len() {
                at = self.css_escape_end(at);
            } else {
                break;
            }
        }
        at
    }

    /// Past the escape at `at`: a code point in hex and the one space that ends it, `\32 `, or one
    /// character, `\:`.
    fn css_escape_end(&self, at: usize) -> usize {
        let digits = self.bytes[at + 1..]
            .iter()
            .take(6)
            .take_while(|b| b.is_ascii_hexdigit())
            .count();
        if digits == 0 {
            return (at + 1 + self.char_at(at + 1).len_utf8()).min(self.bytes.len());
        }
        let end = at + 1 + digits;
        end + usize::from(self.bytes.get(end).is_some_and(u8::is_ascii_whitespace))
    }

    /// A name an at-rule declares, `@keyframes fade`; none that interpolates, `@keyframes #{$x}`.
    fn css_declare(&mut self, css: &Css, start: usize, end: usize) {
        let after = &self.text[end..];
        if css
            .interpolations
            .iter()
            .any(|open| after.starts_with(&**open))
        {
            return;
        }
        self.css_declare_piece(start, end);
    }

    /// A name declared, cut at its escapes: `.sm\:flex` is `sm` and `flex`.
    fn css_declare_piece(&mut self, start: usize, end: usize) {
        let mut piece = start;
        let mut at = start;
        while at < end {
            if self.bytes[at] == b'\\' {
                self.push(piece, at, Kind::Declaration);
                at = self.css_escape_end(at).min(end);
                piece = at;
            } else {
                at += 1;
            }
        }
        self.push(piece, end.min(self.bytes.len()), Kind::Declaration);
    }

    /// A rule's selector, from `at` to its `{` at `end`: the classes, ids and placeholders it
    /// names; a LESS mixin's parameters.
    fn css_selector(&mut self, css: &Css, from: usize, end: usize) {
        let mut at = from;
        while at < end {
            match self.bytes[at] {
                b'"' | b'\'' => at = self.css_string_end(at),
                b'[' => at = self.balanced(at + 1, '[', ']'),
                b'/' => match self.css_comment(at) {
                    Some(comment_end) => at = comment_end,
                    None => at += 1,
                },
                // `:hover`, `::before`: a pseudo-class's name is the language's; what it holds is
                // a selector, `:not(.active)`, `:where(.row)`.
                b':' => {
                    at = self
                        .css_name_end(at + 1 + usize::from(self.bytes.get(at + 1) == Some(&b':')));
                    if self.bytes.get(at) == Some(&b'(') {
                        let close = self.balanced(at + 1, '(', ')').min(end);
                        self.css_selector(css, at + 1, close.saturating_sub(1).max(at + 1));
                        at = close;
                    }
                }
                b'.' | b'#' => at = self.css_selector_name(css, at, end, true),
                b'%' if css.placeholders => at = self.css_selector_name(css, at, end, false),
                _ => at += 1,
            }
        }
    }

    /// The class, id or placeholder at `at`, declared: where the selector goes on. Each piece of a
    /// name an interpolation cuts is declared, `.#{$prefix}list-group-horizontal`.
    fn css_selector_name(&mut self, css: &Css, at: usize, end: usize, mixin: bool) -> usize {
        let start = at + 1;
        let mut name_end = start;
        let mut piece = start;
        loop {
            if let Some(open) = css
                .interpolations
                .iter()
                .find(|open| self.text[piece..].starts_with(&***open))
            {
                piece = self.balanced(piece + open.len(), '{', '}').min(end);
                name_end = piece;
                continue;
            }
            let piece_end = self.css_name_end(piece);
            if piece_end == piece {
                break;
            }
            let first = self.bytes[piece];
            // A name begins with a letter, `-` or `_`, and goes on with digits: `.col-6`, and no
            // number, `#fff` read where a selector is.
            if piece > start || first.is_ascii_alphabetic() || matches!(first, b'-' | b'_' | b'\\')
            {
                self.css_declare_piece(piece, piece_end);
            }
            piece = piece_end;
            name_end = piece_end;
        }
        if name_end == start {
            return start;
        }
        // `.bordered(@width; @color) {`, `.mixin (@a) {`: a LESS mixin's parameters.
        let open = name_end
            + self.bytes[name_end..end]
                .iter()
                .take_while(|b| **b == b' ')
                .count();
        if mixin && css.mixin_classes && self.bytes.get(open) == Some(&b'(') {
            let close = self.balanced(open + 1, '(', ')').min(end);
            self.css_parameters(css, open + 1, close);
            return close;
        }
        name_end
    }

    /// The parameters between `from` and `to`: the variable each opens with, `($size, $color: red)`.
    fn css_parameters(&mut self, css: &Css, from: usize, to: usize) {
        let mut first = true;
        let mut at = from;
        while at < to {
            let byte = self.bytes[at];
            if matches!(byte, b',' | b';') {
                first = true;
                at += 1;
            } else if first && css.variables.contains(&byte) {
                let end = self.css_name_end(at + 1);
                self.push(at, end, Kind::Declaration);
                first = false;
                at = end;
            } else {
                if !byte.is_ascii_whitespace() {
                    first = false;
                }
                at += 1;
            }
        }
    }

    /// A declaration from `at` to its end at `end`: a custom property's or a variable's name,
    /// declared; a property's, held to known typos; a `content:`'s text. Where the scan goes on.
    fn css_declaration(&mut self, css: &Css, from: usize, end: usize) -> usize {
        let byte = self.bytes[from];
        let name_end = if css.variables.contains(&byte) {
            self.css_name_end(from + 1)
        } else {
            self.css_name_end(from)
        };
        let colon = self.text[name_end..end].trim_start().starts_with(':');
        let name = &self.text[from..name_end];
        if colon && name_end > from {
            if name.starts_with("--") || css.variables.contains(&byte) {
                // `--brand-color: #336;`, `$brand: red;`.
                self.push(from, name_end, Kind::Declaration);
            } else if byte.is_ascii_lowercase() {
                // `widht: 1px;`: the language's property, held to known typos.
                self.push(from, name_end, Kind::Value);
            }
            // `content: "Hello"`: the one value that is text.
            if name == "content" {
                self.css_content(css, name_end, end);
            }
        }
        // `color: red /* the brand's */;`, a map's `// the first`: a comment in a value is one.
        let mut at = name_end;
        while at < end {
            match self.bytes[at] {
                b'"' | b'\'' => at = self.css_string_end(at),
                b'u' if self.text[at..end].starts_with("url(") => {
                    at = self.balanced(at + 4, '(', ')');
                }
                b'/' => at = self.css_comment(at).unwrap_or(at + 1),
                _ => at += 1,
            }
        }
        end.max(from + 1)
    }

    /// The strings of a `content:` value, from `from` to `end`, as text cut at their escapes; one
    /// that interpolates is a template's, and none.
    fn css_content(&mut self, css: &Css, from: usize, end: usize) {
        let mut at = from;
        while at < end {
            let byte = self.bytes[at];
            // `content: url("icon.svg")`: a path, no text.
            if self.text[at..end].starts_with("url(") {
                at = self.balanced(at + 4, '(', ')');
                continue;
            }
            if byte != b'"' && byte != b'\'' {
                at += 1;
                continue;
            }
            let close = self.css_string_end(at);
            let inner = &self.text[at + 1..close.saturating_sub(1).max(at + 1)];
            if !css
                .interpolations
                .iter()
                .any(|open| inner.contains(&**open))
            {
                let mut piece = at + 1;
                let mut i = at + 1;
                while i + 1 < close {
                    if self.bytes[i] == b'\\' {
                        self.push(piece, i, Kind::String);
                        // `\f101`, `\a`: a code point in hex, and one space after it.
                        let digits = self.bytes[i + 1..close - 1]
                            .iter()
                            .take(6)
                            .take_while(|b| b.is_ascii_hexdigit())
                            .count();
                        i += 1 + digits.max(1);
                        if digits > 0 && self.bytes.get(i) == Some(&b' ') {
                            i += 1;
                        }
                        piece = i;
                    } else {
                        i += 1;
                    }
                }
                self.push(piece, close.saturating_sub(1).max(piece), Kind::String);
            }
            at = close;
        }
    }

    /// The at-rule at `at`: a keyframes', a mixin's or a function's name declared, its parameters;
    /// a LESS variable, `@brand: red;`; any other read past to its block or its `;`.
    fn css_at_rule(&mut self, css: &Css, at: usize) -> usize {
        let name_end = self.css_name_end(at + 1);
        let name = &self.text[at + 1..name_end];
        let end = self.css_item_end(at);
        // `@brand: red;`: a LESS variable.
        if css.variables.contains(&b'@') && self.text[name_end..end].trim_start().starts_with(':') {
            return self.css_declaration(css, at, end);
        }
        let keyframes = name.ends_with("keyframes");
        if keyframes || css.mixins.iter().any(|mixin| **mixin == *name) {
            let word = self.css_blank(name_end);
            let word_end = self.css_name_end(word);
            if word_end > word {
                self.css_declare(css, word, word_end);
            }
            if !keyframes && self.bytes.get(word_end) == Some(&b'(') {
                let close = self.balanced(word_end + 1, '(', ')').min(end);
                self.css_parameters(css, word_end + 1, close);
            }
        }
        // A block's `{` is read as the next item's start: its items are the rule's.
        if self.bytes.get(end) == Some(&b'{') {
            end + 1
        } else {
            end
        }
    }
}
