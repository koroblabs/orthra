//! Brackets: a scope's opened, parentheses that may be a function's parameters, an object
//! assigned or a type's, and what closing one ends.

use crate::{Token, rules::Mark};

use super::{Closed, Declarer, Event, FormToken, Frame, Last, Pending, Tentative};

impl Declarer<'_> {
    pub(crate) fn open(&mut self, bracket: char, depth: u32, tight: bool, out: &mut Vec<Token>) {
        self.form(FormToken::Open(bracket), depth, out);
        self.settle_qualifier(out);
        if let (Some(statement), Some(rules)) = (&mut self.statement, &self.rules.statements) {
            statement.open(rules, bracket, depth);
        }
        if let Some(typed) = &mut self.typed
            && let Some(name) = typed.open(bracket, depth, tight)
        {
            self.declare(name, out);
        }
        // A function's parameters these rules read: no arrow's to find, `Add(int a) => a`.
        let claimed = self
            .typed
            .as_ref()
            .is_some_and(|typed| typed.lists(depth + 1));
        if let Some(held) = self.held.take()
            && bracket == '['
        {
            self.declare(held, out);
        }
        self.settle_keys(matches!(bracket, '[' | '('), out);
        self.began = 0;
        let member = bracket == '(' && self.member.is_some_and(|member| member.depth == depth);
        // `(): { ok: boolean } =>`: the return type's object.
        let returns = bracket == '{'
            && self
                .closed
                .as_ref()
                .is_some_and(|closed| closed.typed && closed.fresh && closed.depth == depth);
        self.settle(Event::Open(bracket), depth, out);
        self.item_open(bracket, depth, out);
        let named = matches!(
            self.last,
            Last::Word {
                reserved: false,
                variable: false,
                accessed: false,
                skip: false,
                ..
            } | Last::Generic
        );
        let assigned = self.assigned.take() == Some(depth);
        let typed = self.colon.take() == Some(depth);
        let started = self.type_start.take() == Some(depth);
        self.last = Last::Open;
        self.pending = Pending::None;
        self.path = None;
        for frame in self
            .frames
            .iter_mut()
            .chain(self.lists.iter_mut())
            .filter(|frame| frame.depth == depth && frame.strict)
        {
            frame.first = false;
            if let Some(tentative) = &mut frame.tentative {
                tentative.named_last = false;
            }
        }
        let rules = self.rules;
        // `enum kind lookup(`: a bracket that says the word named no scope.
        let mut open = [0; 4];
        let bracket_text: &str = bracket.encode_utf8(&mut open);
        self.waiting.retain(|waiting| {
            waiting.depth != depth
                || !rules.scopes[waiting.scope]
                    .cancel
                    .iter()
                    .any(|c| &**c == bracket_text)
        });
        let mut entered = Vec::new();
        let mut names = Vec::new();
        self.waiting.retain_mut(|waiting| {
            if waiting.depth != depth {
                return true;
            }
            let scope = &rules.scopes[waiting.scope];
            if bracket == scope.open && waiting.angle <= 0 {
                let mut frame = Frame::new(scope.mark.clone(), depth + scope.depth, depth);
                frame.strings = scope.strings;
                frame.scope = Some(waiting.scope);
                entered.push(frame);
                // `func (r *T) Name(`: the name between, and the brackets after it.
                names.extend(waiting.name.take());
                waiting.entered = true;
                return scope.again;
            }
            waiting.name = None;
            // A body opened before the bracket the scope waits for: `fn` with no `(` is no
            // function. Inside its generics, `<T extends { id: string }>(`, it is a type's.
            !(bracket == '{' && scope.open != '{' && waiting.angle <= 0)
        });
        let took = !entered.is_empty();
        self.frames.extend(entered);
        for name in names {
            self.declare(name, out);
        }
        // Parentheses no keyword named, which what follows them may make a function's.
        if bracket == '(' && !took && !claimed && rules.arrow.is_some() {
            let mut frame = Frame::new(Mark::Params, depth + 1, depth);
            frame.tentative = Some(Tentative {
                // A method named by a keyword, `delete(key) {`, is named all the same.
                named: named || member,
                member,
                ..Tentative::empty()
            });
            self.frames.push(frame);
        }
        if bracket == '{'
            && assigned
            && let Some(mark) = self
                .lists
                .iter()
                .rev()
                .find(|list| list.depth == depth)
                .and_then(|list| list.object.clone())
        {
            let mut frame = Frame::new(mark, depth + 1, depth);
            if matches!(frame.mark, Mark::Keys) {
                frame.tentative = Some(Tentative::empty());
            }
            self.frames.push(frame);
        }
        // An object type, after the `:` of a parameter, a member or a variable, after what a
        // type follows, in generics after a name, or as a return type: its members.
        let annotated = started
            || (typed
                && self.frames.iter().chain(self.lists.iter()).any(|frame| {
                    frame.depth == depth
                        && matches!(frame.mark, Mark::Params | Mark::Members | Mark::First)
                        && frame.strict
                }));
        let generic = rules.types && self.generic.is_some_and(|(at, _)| at == depth);
        if bracket == '{' && !took && (annotated || generic || returns) {
            self.frames
                .push(Frame::new(Mark::Members, depth + 1, depth));
        }
        // A type in parentheses, `env: ({ name: string } | Other)[]`: what opens it is a type.
        if bracket == '(' && annotated {
            self.type_start = Some(depth + 1);
        }
    }

    /// A literal: a number, a string, a character. What follows it is not a closure's `|`.
    pub(crate) fn value(&mut self, depth: u32, out: &mut Vec<Token>) {
        self.form(FormToken::Other, depth, out);
        self.settle_qualifier(out);
        if let Some(statement) = &mut self.statement {
            statement.value(depth);
        }
        self.item_value(depth);
        for waiting in self.waiting.iter_mut().filter(|w| w.depth == depth) {
            waiting.name = None;
        }
        if let Some(typed) = &mut self.typed
            && let Some(name) = typed.value(depth)
        {
            self.declare(name, out);
        }
        if let Some(held) = self.held.take() {
            self.declare(held, out);
        }
        self.settle(Event::Value, depth, out);
        self.began = 0;
        self.pending = Pending::None;
        self.last = Last::Value;
        self.assigned = None;
        self.colon = None;
        self.type_start = None;
        for frame in self
            .frames
            .iter_mut()
            .chain(self.lists.iter_mut())
            .filter(|frame| frame.depth == depth && frame.strict)
        {
            frame.first = false;
            if let Some(tentative) = &mut frame.tentative {
                tentative.named_last = false;
            }
        }
    }

    pub(crate) fn close(&mut self, bracket: char, depth: u32, out: &mut Vec<Token>) {
        self.form(FormToken::Other, depth, out);
        self.settle_qualifier(out);
        if let Some(layout) = &mut self.layout {
            layout.close(depth);
        }
        if let Some(statement) = &mut self.statement
            && let Some(function) = statement.close(depth)
        {
            self.declare(function, out);
        }
        if let Some(typed) = &mut self.typed
            && let Some(name) = typed.close(bracket, depth)
        {
            self.declare(name, out);
        }
        if let Some(held) = self.held.take() {
            self.declare(held, out);
        }
        self.settle(Event::Close, depth, out);
        self.item_close(depth, out);
        self.began = 0;
        self.last = Last::Value;
        self.pending = Pending::None;
        // `- (void)greet`: the name after a closing bracket a list's keywords hold.
        let closing = bracket.to_string();
        if self.lists.iter().any(|frame| {
            frame.depth == depth
                && matches!(&frame.mark, Mark::Keywords(keywords) if keywords.iter().any(|k| **k == *closing))
        }) {
            self.pending = Pending::Name;
        }
        self.path = None;
        self.assigned = None;
        self.colon = None;
        self.type_start = None;
        if self.generic.is_some_and(|(at, _)| at > depth) {
            self.generic = None;
        }
        for frame in &mut self.frames {
            if frame.base == depth
                && matches!(frame.mark, Mark::Keys)
                && let Some(tentative) = frame.tentative.take()
            {
                self.keys = Some(tentative.names);
            }
            if frame.base == depth && !frame.closure && matches!(frame.mark, Mark::Params) {
                // A function's own parameters, already declared, have a return type all the same.
                let (names, named, member) = frame
                    .tentative
                    .take()
                    .map_or((Vec::new(), true, false), |tentative| {
                        (tentative.names, tentative.named, tentative.member)
                    });
                self.closed = Some(Closed {
                    depth,
                    names,
                    named,
                    member,
                    typed: false,
                    fresh: false,
                });
            }
        }
        self.frames
            .retain(|frame| frame.base < depth || (frame.closure && frame.depth <= depth));
        self.lists.retain(|list| list.depth <= depth);
        self.waiting.retain(|waiting| waiting.depth <= depth);
        self.ternaries.retain(|at| *at <= depth);
        // A member ends with the bracket that closes it: `area(scale) { ... }`, `sides: number[]`.
        for frame in &mut self.frames {
            if frame.depth == depth && matches!(frame.mark, Mark::Members) {
                frame.first = true;
                frame.angle = 0;
            }
        }
    }
}
