//! A mark: a bracket, which nests, a closing one that closes none, and a run of operators, `::`,
//! `->`, `=>`, read as one.

use super::{OPERATORS, Scanner};
use crate::{Kind, rules::StringRule};

/// A bracket with none of the rules' callers right before it.
pub(super) const NO_CALLER: u16 = u16::MAX;

impl Scanner<'_, '_> {
    /// Which of the rules' callers is the word right before the bracket at `at`, past spaces:
    /// `message(` and `MACRO (`.
    fn caller(&self, at: usize) -> u16 {
        let end = at
            - self.bytes[..at]
                .iter()
                .rev()
                .take_while(|byte| matches!(byte, b' ' | b'\t'))
                .count();
        let start = end
            - self.bytes[..end]
                .iter()
                .rev()
                .take_while(|byte| self.rules.names(**byte))
                .count();
        let word = &self.text[start..end];
        self.rules
            .callers
            .iter()
            .position(|caller| &**caller == word)
            .and_then(|i| u16::try_from(i).ok())
            .unwrap_or(NO_CALLER)
    }

    /// Whether `rule` may open here: one with no `inside` anywhere, one with it in the brackets
    /// of one of its words.
    pub(super) fn inside(&self, rule: &StringRule) -> bool {
        rule.inside.is_empty()
            || (self.depth as usize)
                .checked_sub(1)
                .and_then(|at| self.callers.get(at))
                .and_then(|caller| self.rules.callers.get(usize::from(*caller)))
                .is_some_and(|caller| rule.inside.contains(caller))
    }

    pub(super) fn mark(&mut self, c: char) {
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
                if !self.rules.callers.is_empty() {
                    let caller = self.caller(start);
                    self.callers.resize(self.depth as usize, NO_CALLER);
                    self.callers.push(caller);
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
                self.callers.truncate(self.depth as usize);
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
            // Haskell's `\\`, the difference of lists, is one mark, and no lambda's `\`.
            '\\' if self.bytes.get(start + 1) == Some(&b'\\') => {
                self.at += 2;
                self.value_ended = false;
                self.declarer
                    .mark(&self.text[start..self.at], self.depth, false, self.out);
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
                // A closure's bar is a mark of its own before a parameter's sign: Ruby's
                // `|*args, &block|`.
                let closure = self.rules.declare.closure;
                let bar = closure == Some(c) && self.text[start + 1..].starts_with(['*', '&']);
                let end = if bar {
                    start + 1
                } else {
                    // And after a parameter's sign alone, `|*|`.
                    let signs = |i: usize| self.bytes[start..start + i].iter().all(|b| *b == b'*');
                    self.text[start..]
                        .char_indices()
                        .find(|&(i, c)| {
                            !OPERATORS.contains(c)
                                || (i > 0 && self.opens_after_mark(start + i))
                                || (i > 0 && Some(c) == closure && signs(i))
                        })
                        .map_or(self.bytes.len(), |(i, _)| start + i)
                };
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
