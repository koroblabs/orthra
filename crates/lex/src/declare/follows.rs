//! What follows a name or a bracket, deciding what it was: a member's name by the mark after
//! it, parentheses by the arrow or the body after them, an object's keys by what follows the
//! object, generics by the `>` that closes them.

use crate::{
    Token,
    rules::{Ends, Mark},
};

use super::{Declarer, Event, Last, Then, typed};

impl Declarer<'_> {
    /// Whether a newline can end a member, which the scanner then says.
    pub(crate) fn reads_lines(&self) -> bool {
        self.rules
            .statements
            .as_ref()
            .is_some_and(|statements| statements.ends != Ends::Semicolons)
            || self.typed.as_ref().is_some_and(typed::Typed::reads_lines)
            || self
                .frames
                .iter()
                .any(|frame| matches!(frame.mark, Mark::Members))
    }

    /// A newline at `depth`, which ends a member after a value: `size = 1` and then `area()`; a
    /// class's member alone on its line is a field, `static instances`.
    /// Whether the code read is a directive's line, `#define`, whose strings are values.
    pub(crate) fn in_directive(&self) -> bool {
        self.typed.as_ref().is_some_and(typed::Typed::reads_lines)
    }

    /// A newline that a `\\` continues does not end a statement.
    /// `line` is where the next line starts, and how far in its first word is: what the layout
    /// reads.
    pub(crate) fn newline(
        &mut self,
        depth: u32,
        continued: bool,
        line: Option<(orthra_text::TextSize, u32)>,
        out: &mut Vec<Token>,
    ) {
        if let Some(typed) = &mut self.typed {
            typed.newline(depth);
        }
        // A newline that ends a statement is its `;`.
        let ends = match self
            .rules
            .statements
            .as_ref()
            .map(|statements| statements.ends)
        {
            // A line that ends with a `,` goes on, as Go's and Ruby's do.
            Some(Ends::Lines) => {
                depth == 0 && !continued && !matches!(self.last, Last::Mark { comma: true, .. })
            }
            Some(Ends::Values) => self
                .statement
                .as_ref()
                .is_some_and(|statement| statement.valued),
            Some(Ends::Layout) => {
                let read = self
                    .layout
                    .as_mut()
                    .zip(line)
                    .map(|(layout, (start, column))| layout.line(start, column));
                if read == Some(super::layout::Line::Resumes)
                    && let Some(statement) = &mut self.statement
                {
                    statement.resume();
                }
                read == Some(super::layout::Line::Begins)
            }
            _ => false,
        };
        if ends {
            self.mark(";", depth, false, out);
            // The next statement is the block's the line is in.
            if let (Some(layout), Some(statement)) = (&self.layout, &mut self.statement) {
                statement.context = layout.context();
            }
        }
        if let Some(member) = self.member
            && !member.key
            && member.depth == depth
        {
            self.member = None;
            self.declare(member.range, out);
        }
        if !matches!(
            self.last,
            Last::Word { .. } | Last::Value | Last::Generic | Last::Mark { postfix: true, .. }
        ) {
            return;
        }
        for frame in &mut self.frames {
            if frame.depth == depth && matches!(frame.mark, Mark::Members) {
                frame.first = true;
                frame.angle = 0;
            }
        }
    }

    /// Generics written after a name, `area<T>`, which make the parentheses after them a
    /// method's: `delta` is how much deeper in `<>` the mark goes.
    pub(super) fn generics(&mut self, mark: &str, depth: u32, delta: i32, last: Last) {
        match &mut self.generic {
            Some((at, angle)) if *at == depth => {
                *angle += delta;
                if *angle <= 0 {
                    self.generic = None;
                    self.last = Last::Generic;
                }
            }
            Some(_) => {}
            None => {
                if delta > 0
                    && mark.starts_with('<')
                    && matches!(
                        last,
                        Last::Word {
                            reserved: false,
                            variable: false,
                            ..
                        }
                    )
                {
                    self.generic = Some((depth, delta));
                }
            }
        }
    }

    /// The keys of the object just closed, declared unless `typed`: a type follows it.
    pub(super) fn settle_keys(&mut self, typed: bool, out: &mut Vec<Token>) {
        if let Some(keys) = self.keys.take()
            && !typed
        {
            for range in keys {
                self.declare(range, out);
            }
        }
    }

    /// What waits on the next event decided by it: a member's name, and the names of
    /// parentheses just closed.
    pub(super) fn settle(&mut self, event: Event<'_>, depth: u32, out: &mut Vec<Token>) {
        self.settle_keys(false, out);
        if let Some(member) = self.member.take() {
            let declared = match event {
                // `async *stream()`: the name is still to come.
                Event::Mark(mark) if self.rules.skip_marks.iter().any(|skip| &**skip == mark) => {
                    self.member = Some(member);
                    false
                }
                // A keyword is a member's name only as a key is written, `{ do: "up" }`, and not
                // by what ends a statement, `return;`.
                Event::Mark(mark) if member.reserved => matches!(mark, ":" | "?:" | "?"),
                Event::Mark(mark) => mark != "," && !mark.starts_with('.'),
                Event::Open(bracket) => bracket == '(',
                _ => false,
            };
            if declared {
                let object = self.frames.iter_mut().rev().find(|frame| {
                    member.key && frame.depth == member.depth && frame.tentative.is_some()
                });
                match object.and_then(|frame| frame.tentative.as_mut()) {
                    Some(tentative) => tentative.names.push(member.range),
                    None => self.declare(member.range, out),
                }
            }
        }
        let Some(mut closed) = self.closed.take() else {
            return;
        };
        let then = if depth != closed.depth {
            match event {
                // An interface's last method, `area(scale: number): number }`.
                Event::Close if depth < closed.depth => {
                    if closed.typed && closed.named {
                        Then::Declare
                    } else {
                        Then::Drop
                    }
                }
                _ if closed.typed => Then::Keep,
                _ => Then::Drop,
            }
        } else {
            let fresh = std::mem::take(&mut closed.fresh);
            match event {
                Event::Mark(mark) if self.rules.arrow.as_deref() == Some(mark) => Then::Declare,
                Event::Mark(":") if !closed.typed => {
                    if self.ternaries.last() == Some(&depth) {
                        Then::Drop
                    } else {
                        closed.typed = true;
                        closed.fresh = true;
                        Then::Keep
                    }
                }
                Event::Open('{') if closed.typed && fresh => Then::Keep,
                // A method's body, `area(scale) {`, or its return type's object, `(): { a: T } =>`.
                // In a language whose parameters name a type first, `void run(int count) {` is the
                // typed rules' to read, and only an arrow makes parameters here: `(a, b) -> a`.
                Event::Open('{') if closed.named && self.rules.typed.is_none() => Then::Declare,
                Event::Open(_) | Event::Word | Event::Value | Event::Close if closed.typed => {
                    Then::Keep
                }
                // A signature's end, `area(scale: number): number;`, and a member's without its
                // type, `constructor(target: Element);`.
                Event::Mark(";" | ",") if (closed.typed && closed.named) || closed.member => {
                    Then::Declare
                }
                Event::Mark(mark)
                    if closed.typed && !(mark.starts_with('=') || mark == ";" || mark == ",") =>
                {
                    Then::Keep
                }
                _ => Then::Drop,
            }
        };
        match then {
            Then::Keep => self.closed = Some(closed),
            Then::Declare => {
                for range in closed.names {
                    self.declare(range, out);
                }
            }
            Then::Drop => {}
        }
    }
}
