//! Marks: what a `:`, a `=`, a `,` or a `;` says of the names before and after it.

use crate::{Token, rules::Mark};

use super::{Declarer, Event, FormToken, Frame, Last, Pending, Waiting};

impl Declarer<'_> {
    /// A mark at `depth`; `tight` when nothing is between it and what came before, as the `<`
    /// of generics is written, `Map<K, V>`, and not a comparison's, `a < b`.
    pub(crate) fn mark(&mut self, mark: &str, depth: u32, tight: bool, out: &mut Vec<Token>) {
        self.form(FormToken::Mark(mark), depth, out);
        if let Some(held) = self.held.take()
            && !(mark.starts_with("::") || mark.starts_with('!'))
        {
            self.declare(held, out);
        }
        // `(a): string => a` returns a type, and `string` is no parameter.
        let typed = self
            .closed
            .as_ref()
            .is_some_and(|closed| closed.typed && closed.depth == depth);
        // `{ ... }[tone]`, `{ ... }.size`: the object is an expression's.
        self.settle_keys(mark.starts_with('.') || mark == "?.", out);
        self.settle(Event::Mark(mark), depth, out);
        // `async *stream()`: a member's name read past by a mark, and still to come.
        let kept = self.member.is_some_and(|member| member.depth == depth);
        let mut typed_name = false;
        if let (Some(typed), Some(rules)) = (&mut self.typed, &self.rules.typed)
            && let Some(name) = typed.mark(rules, mark, depth, tight)
        {
            self.declare(name, out);
            typed_name = true;
        }
        let last = self.last;
        // A keyword followed as a name is, `{ type: "card" }`, `item.class`, begins nothing: the
        // scopes it began waiting for are the last ones, before any mark cancels one.
        if matches!(mark, ":" | "," | "." | "?." | "?:" | "?" | "=") {
            let began = std::mem::take(&mut self.began);
            self.waiting
                .truncate(self.waiting.len().saturating_sub(began));
        }
        self.began = 0;
        // `enum Kind KINDS[2] = {`: a mark that says the word named no scope.
        let scopes = &self.rules.scopes;
        self.waiting.retain(|waiting| {
            waiting.depth != depth || !scopes[waiting.scope].cancel.iter().any(|c| &**c == mark)
        });
        let skip_mark = self.rules.skip_marks.iter().any(|skip| &**skip == mark);
        if let (Some(statement), Some(rules)) = (&mut self.statement, &self.rules.statements) {
            // `test -f x && name=1`: a separator ends a statement as a `;` does.
            if mark == ";"
                || rules
                    .separators
                    .iter()
                    .any(|separator| &**separator == mark)
            {
                statement.end(depth);
            } else if statement.mark(rules, mark, skip_mark, depth) {
                self.declare_statement(out);
            }
        }
        self.item_mark(mark, depth, out);
        // A scope of `again` ends at a `,`: `(func(a int) error, b)`; not at one between its
        // type's parameters, F#'s `let ignore<'ok, 'error> (tro: ...)`.
        let scopes = &self.rules.scopes;
        self.waiting
            .retain(|w| w.depth != depth || mark != "," || !scopes[w.scope].again || w.angle > 0);
        for waiting in self.waiting.iter_mut().filter(|w| w.depth == depth) {
            waiting.name = None;
        }
        self.last = Last::Mark {
            postfix: self.rules.postfix.iter().any(|postfix| &**postfix == mark),
            access: matches!(mark, "::" | "->" | "?->" | "." | "?."),
            comma: mark == ",",
        };
        // `{ def: :x }`, `class: name`: a keyword written as a key, its `:` against it.
        let key = tight && mark == ":" && matches!(last, Last::Word { reserved: true, .. });
        match self.pending {
            Pending::Bang if mark.starts_with('!') => self.pending = Pending::Name,
            // `function &name()`, `function* name()`: still the name to come.
            Pending::Name if skip_mark && !key => {}
            _ => self.pending = Pending::None,
        }
        // `data Color = Red | Green`: the name after a mark a list's keywords hold.
        let keyword = |frame: &Frame| {
            frame.depth == depth
                && matches!(&frame.mark, Mark::Keywords(keywords) if keywords.iter().any(|k| &**k == mark))
        };
        if self.frames.iter().chain(&self.lists).any(keyword) {
            self.pending = Pending::Name;
        }
        // `function M.greet`: the name was a qualifier's, and the keyword's is still to come.
        match self.qualifier {
            Some((_, at, _))
                if at == depth && self.rules.qualified.iter().any(|q| &**q == mark) =>
            {
                self.qualifier = None;
                self.pending = Pending::Name;
            }
            _ => self.settle_qualifier(out),
        }
        if self.path == Some(depth) && matches!(mark, "\\" | "::") {
            return;
        }
        self.path = None;
        let named = match &self.rules.named {
            Some(named) => mark == &**named,
            None => mark.starts_with(':') && !mark.starts_with("::"),
        };
        let assigned = mark.starts_with('=') && !mark[1..].starts_with(['=', '>']);
        self.assigned = assigned.then_some(depth);
        if let Last::Word {
            range,
            variable,
            depth: at,
            reserved,
            accessed,
            ..
        } = last
            && !accessed
        {
            let marked = self
                .frames
                .iter()
                .chain(self.lists.iter())
                .filter(|frame| frame.depth == at && at == depth)
                .any(|frame| match frame.mark {
                    Mark::Named => named && !variable && !reserved,
                    Mark::Assigned => assigned && !variable && !reserved,
                    _ => false,
                });
            if marked || (assigned && variable && self.rules.assign) {
                self.declare(range, out);
            }
        }
        // `x => x`: a parameter.
        if let Some(arrow) = &self.rules.arrow
            && mark == &**arrow
            && !typed
            && !typed_name
            && let Last::Word {
                range,
                variable: false,
                depth: at,
                reserved: false,
                accessed: false,
                skip: false,
            } = last
            && at == depth
        {
            self.declare(range, out);
        }
        self.colon = None;
        self.type_start = self
            .rules
            .type_marks
            .iter()
            .any(|ty| &**ty == mark)
            .then_some(depth);
        if mark == "?" {
            self.ternaries.push(depth);
        } else if matches!(mark, ":" | "?:" | "!:") {
            if mark == ":" && self.ternaries.last() == Some(&depth) {
                self.ternaries.pop();
            } else {
                self.colon = Some(depth);
            }
        }
        // `<` opens generics only written tight; `=>`, `>=` and `->` close none, and `<=` and
        // Go's `chan<-` open none.
        let opens = if tight && !mark.contains(['=', '-']) {
            mark.matches('<').count() as i32
        } else {
            0
        };
        let closes = if mark.contains(['=', '-']) {
            0
        } else {
            mark.matches('>').count() as i32
        };
        self.generics(mark, depth, opens - closes, last);
        for frame in self
            .frames
            .iter_mut()
            .chain(self.lists.iter_mut())
            .filter(|frame| frame.depth == depth)
        {
            frame.angle = (frame.angle + opens - closes).max(0);
            if let Some(tentative) = &mut frame.tentative {
                tentative.named_last = false;
            }
            if mark == "," {
                // `c0, c1 = j0, j1`: a line's values name no one; `Box<K, V>`'s `,` is its own.
                let level = i32::from(frame.angled);
                if frame.angle == level && !(matches!(frame.mark, Mark::Lines) && frame.after) {
                    frame.first = true;
                }
                // `use A as B, C`: what follows the next `as`.
                if matches!(frame.mark, Mark::After(_)) {
                    frame.after = false;
                }
            } else if mark == ";" && matches!(frame.mark, Mark::Members) {
                frame.first = true;
                frame.angle = 0;
            } else if mark == ";" && matches!(frame.mark, Mark::Fields | Mark::Lines) {
                // A line's end, which `item_mark` has read.
                frame.first = true;
            } else if kept && matches!(frame.mark, Mark::Members | Mark::Keys) {
                frame.first = true;
            } else if frame.strict {
                // `@Input() name`, `!flag`: what an item opens with is no name of it, unless it
                // is read past, `*stream`, or opens a parameter's, `...rest`.
                let rest =
                    matches!(frame.mark, Mark::Params) && self.rules.rest.as_deref() == Some(mark);
                if !(skip_mark || rest) {
                    frame.first = false;
                }
            } else if mark.starts_with('&') && !skip_mark {
                // `|&other|` is a pattern's, which a name alone is not; Ruby's `&block`, which
                // its rules read past, is a name.
                frame.first = false;
            }
        }
        let lists = &self.rules.lists;
        self.lists.retain(|list| {
            list.depth != depth
                || list
                    .until
                    .is_none_or(|index| lists[index].until.as_deref() != Some(mark))
        });
        if mark == ";" {
            self.lists.retain(|list| list.depth != depth);
            self.waiting.retain(|waiting| waiting.depth != depth);
            self.frames
                .retain(|frame| !(frame.closure && frame.depth == depth));
            self.generic = None;
        }
        if let Some(bar) = self.rules.closure
            && mark.len() == bar.len_utf8()
            && mark.starts_with(bar)
        {
            if let Some(at) = self
                .frames
                .iter()
                .rposition(|frame| frame.closure && frame.depth == depth)
            {
                self.frames.remove(at);
            } else if matches!(
                last,
                Last::Nothing | Last::Mark { .. } | Last::Open | Last::Word { reserved: true, .. }
            ) {
                let mut frame = Frame::new(Mark::First, depth, depth);
                frame.closure = true;
                self.frames.push(frame);
            }
        }
        for waiting in self
            .waiting
            .iter_mut()
            .filter(|waiting| waiting.depth == depth)
        {
            if self.rules.scopes[waiting.scope].generics && !matches!(mark, "->" | "=>") {
                waiting.angle += mark.matches('<').count() as i32;
                waiting.angle -= mark.matches('>').count() as i32;
            }
        }
        // `\x y -> ...`: a list a mark begins.
        for &index in &self.rules.mark_lists {
            let list = &self.rules.lists[index];
            if &*list.after == mark {
                let mut frame = Frame::new(list.mark.clone(), depth, depth);
                frame.until = (list.until.is_some() || !list.ends.is_empty()).then_some(index);
                frame.strings = list.strings;
                self.lists.push(frame);
            }
        }
        // `->(x)`: a scope a mark begins.
        for &scope in &self.rules.mark_scopes {
            if &*self.rules.scopes[scope].after == mark {
                self.waiting.push(Waiting {
                    scope,
                    depth,
                    angle: 0,
                    named: false,
                    entered: false,
                    name: None,
                });
            }
        }
        // A generic list closed: `struct Box<T>`'s `>`.
        self.frames
            .retain(|frame| !(frame.angled && frame.depth == depth && frame.angle == 0));
        // `struct Box<T>`: a scope whose bracket is a `<`, written against the name.
        if opens > 0 {
            let scopes = &self.rules.scopes;
            let mut entered = Vec::new();
            self.waiting.retain(|waiting| {
                let scope = &scopes[waiting.scope];
                if waiting.depth != depth || scope.open != '<' {
                    return true;
                }
                let mut frame = Frame::new(scope.mark.clone(), depth, depth);
                frame.angled = true;
                frame.scope = Some(waiting.scope);
                frame.angle = opens - closes;
                entered.push(frame);
                false
            });
            self.frames
                .extend(entered.into_iter().filter(|frame| frame.angle > 0));
        }
    }
}
