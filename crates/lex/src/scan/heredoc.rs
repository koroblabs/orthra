//! Heredocs, `<<EOF` ... `EOF`: the body is the lines after the line that opens one, up to its
//! terminator alone on a line. The rest of that line is code, `expect_offense(<<~RUBY)`, and may
//! open another, whose body follows the first one's terminator: `diff(<<~A, <<~B)`.

use orthra_text::TextRange;

use super::{Scanner, is_word};
use crate::{
    Kind, Token,
    rules::{HeredocRule, StringRule},
};

/// A heredoc opened on the line being read, whose body the scan reads past at the line's end.
#[derive(Clone, PartialEq)]
pub(super) struct Pending {
    rule: usize,
    /// Its terminator is quoted with the rule's `raw`: no interpolation in it.
    raw: bool,
    body: usize,
    body_end: usize,
    /// Past the terminator.
    end: usize,
    /// The language its name makes its body: an index of the rule's `languages`.
    language: Option<usize>,
}

impl Scanner<'_, '_> {
    pub(super) fn heredoc(&mut self) -> bool {
        let rules = self.rules;
        let Some((index, rule)) = rules
            .heredocs
            .iter()
            .enumerate()
            .find(|(_, rule)| self.text[self.at..].starts_with(&*rule.open))
        else {
            return false;
        };
        let mut at = self.at + rule.open.len();
        // `cat << EOF`, and not Ruby's `class << self`.
        if !rule.tight {
            at += self.text[at..]
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .count();
        }
        let quote = self.text[at..]
            .chars()
            .next()
            .filter(|c| *c == '"' || *c == '\'');
        if let Some(quote) = quote {
            at += quote.len_utf8();
        } else if rule.capitalized && !self.text[at..].starts_with(|c: char| c.is_uppercase()) {
            // `<<END`, and not `items <<item`.
            return false;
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
        // The body begins on the next line, or after the terminator of one opened before it on
        // the same line.
        let line_end = self.heredocs.last().map_or(head_end, |last| last.end);
        let Some(newline) = self.text[line_end..].find('\n') else {
            return false;
        };
        let body = line_end + newline + 1;
        let (body_end, end) = self.terminator(body, name);
        let language = rule
            .languages
            .iter()
            .position(|(label, _)| label.eq_ignore_ascii_case(name));
        self.heredocs.push(Pending {
            rule: index,
            raw: quote.is_some() && quote == rule.raw,
            body,
            body_end,
            end,
            language,
        });
        self.declarer.value(self.depth, self.out);
        self.value_ended = true;
        self.at = head_end;
        true
    }

    /// The terminator: the name alone at the start of a line, after its indentation. Where the
    /// body ends, and where the scan goes on; the end of the text if no line closes it.
    fn terminator(&self, body: usize, name: &str) -> (usize, usize) {
        let mut line = body;
        loop {
            if line >= self.bytes.len() {
                return (self.bytes.len(), self.bytes.len());
            }
            let indent = self.text[line..]
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .count();
            let after = line + indent;
            if self.text[after..].starts_with(name)
                && !self.text[after + name.len()..].starts_with(is_word)
            {
                return (line, after + name.len());
            }
            match self.text[line..].find('\n') {
                Some(i) => line += i + 1,
                None => line = self.bytes.len(),
            }
        }
    }

    /// At the end of the line that opened them: each heredoc's body, and the scan goes on past
    /// the last terminator.
    pub(super) fn heredoc_bodies(&mut self) {
        let pending = std::mem::take(&mut self.heredocs);
        for heredoc in &pending {
            let rule = &self.rules.heredocs[heredoc.rule];
            self.heredoc_body(rule, heredoc);
            self.at = self.at.max(heredoc.end);
        }
    }

    fn heredoc_body(&mut self, rule: &HeredocRule, heredoc: &Pending) {
        let (body, body_end) = (heredoc.body, heredoc.body_end);
        if rule.skip {
            // Another program's input, and no text: `cat <<EOF`, a Ruby test's source.
        } else if let Some((_, language)) = heredoc.language.map(|i| &rule.languages[i])
            && self.knows(language)
        {
            // `<<<HTML`: another language's, its interpolations none of its text. PHP's is code
            // from its first line, `<<<'PHP'` with or without its `<?php`.
            let from = self.out.len();
            self.region(body, body_end, language, true);
            if !heredoc.raw {
                let cut = self.interpolations(rule, body, body_end);
                self.cut_out(from, &cut);
            }
        } else if heredoc.raw {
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
                whole: false,
                cut: true,
                value: false,
                doc: false,
                repeats: false,
                commands: false,
                doubled: false,
                annotation: false,
                holds: None,
                suffixes: Vec::new(),
                nests: None,
                spec: None,
                inside: Vec::new(),
                spaced: false,
                keys: Vec::new(),
                follows: Vec::new(),
                declares: false,
                unless: Vec::new(),
                stops: Vec::new(),
            };
            self.content_until(&string, body, body_end);
        }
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
    /// Where values interpolate in a body from `from` to `to`, past its escapes.
    fn interpolations(&self, rule: &HeredocRule, from: usize, to: usize) -> Vec<TextRange> {
        let mut found = Vec::new();
        let mut at = from;
        while at < to {
            let c = self.char_at(at);
            if Some(c) == rule.escape && self.is_escape(at, &rule.escapes) {
                at = self.escape_end(at);
            } else if let Some(end) = self.interpolation(at, &rule.interpolate) {
                found.push(self.range(at, end.min(to)));
                at = end;
            } else {
                at += c.len_utf8();
            }
        }
        found
    }

    /// The tokens found from `from` on, with `cut` cut out of their text: a declaration that
    /// takes in some of it is none, and what reads past keeps it.
    fn cut_out(&mut self, from: usize, cut: &[TextRange]) {
        if cut.is_empty() {
            return;
        }
        let found: Vec<Token> = self.out.drain(from..).collect();
        for token in found {
            let overlaps = |range: &&TextRange| {
                range.start() < token.range.end() && token.range.start() < range.end()
            };
            if !cut.iter().any(|range| overlaps(&range)) {
                self.out.push(token);
                continue;
            }
            match token.kind {
                Kind::Skip | Kind::Test => self.out.push(token),
                Kind::Declaration => {}
                Kind::Prose | Kind::Comment | Kind::Doc | Kind::String | Kind::Value => {
                    let mut start = token.range.start();
                    for range in cut.iter().filter(overlaps) {
                        if range.start() > start {
                            self.out.push(Token {
                                range: TextRange::new(start, range.start()),
                                ..token
                            });
                        }
                        start = start.max(range.end());
                    }
                    if token.range.end() > start {
                        self.out.push(Token {
                            range: TextRange::new(start, token.range.end()),
                            ..token
                        });
                    }
                }
            }
        }
    }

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
}
