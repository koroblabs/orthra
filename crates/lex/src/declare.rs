//! Which names a file declares, from the words and marks of its code as the scanner reads them,
//! by its language's `[declare]` rules: the name after a keyword, the names a scope's brackets
//! hold, the names of a list up to its `;`, a variable assigned to, and the parameters of a
//! function that no keyword names, `(a, b) => a`, known by what follows their `)`.

use orthra_text::TextRange;
use rustc_hash::FxHashMap;

use crate::{
    Kind, Token,
    rules::{Declare, Mark, Word},
};

mod brackets;
mod follows;
mod shift;
mod typed;

pub(crate) use shift::shifted;

/// A reference compared by what it points at, not by what that holds: a scanner's state is the
/// same as another's when it reads by the same rules, which need not be compared field by field.
pub(crate) struct Shared<'a, T>(&'a T);

impl<T> Clone for Shared<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Shared<'_, T> {}

impl<T> PartialEq for Shared<'_, T> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl<T> std::ops::Deref for Shared<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.0
    }
}

/// What the declarer has read so far: cloned at the points an incremental scan may resume from,
/// and compared there with the scan before an edit, which it meets again when the two are equal.
#[derive(Clone, PartialEq)]
pub(crate) struct Declarer<'a> {
    rules: Shared<'a, Declare>,
    /// What each word the rules name is to them.
    words: Shared<'a, FxHashMap<Box<str>, Word>>,
    /// The language the declarations are of.
    language: u16,
    /// After a keyword of `after`, waiting for the name it declares.
    pending: Pending,
    /// A pattern's name, declared unless what follows makes it a constructor: `let Some(x)`.
    held: Option<TextRange>,
    /// Whether the keyword pending is one of `patterns`.
    pattern: bool,
    /// Declaring the parts of a path, at this depth: `namespace App\Models`.
    path: Option<u32>,
    /// Scopes whose keyword was read, waiting for their bracket, each with how deep inside `<>`
    /// the code is.
    waiting: Vec<Waiting>,
    /// Scopes entered, innermost last.
    frames: Vec<Frame>,
    /// Lists entered, each up to its `;`.
    lists: Vec<Frame>,
    /// A member's name, declared if what follows makes it one: `size:`, `area(`, and not the
    /// `size` of `{ size }`.
    member: Option<Member>,
    /// The keys of an object just closed, declared unless a type follows it: the object of
    /// `const TONE = { good: "green" } as const` is no variable's object, but an expression's.
    keys: Option<Vec<TextRange>>,
    /// The names of the parentheses just closed, declared if what follows makes them a
    /// function's parameters.
    closed: Option<Closed>,
    /// The depths of the `?` read whose `:` has not come: a `:` after `)` may be a ternary's.
    ternaries: Vec<u32>,
    /// A `<` right after a name, and how deep inside `<>` the code is since: `area<T>(`.
    generic: Option<(u32, i32)>,
    /// The depth of the `=` just read: an object opened right after it is assigned.
    assigned: Option<u32>,
    /// The depth of the `:` just read that is no ternary's: an object opened right after it is
    /// a type's, `(options: { verbose: boolean })`.
    colon: Option<u32>,
    /// The depth of the word or mark just read that a type follows, `as`: an object opened
    /// right after it is a type's.
    type_start: Option<u32>,
    /// How many scopes the word just read began waiting for: none, when a mark that a name
    /// takes follows it, `{ class: "card" }`.
    began: usize,
    /// Names declared after their type, for a language with `[declare.typed]`.
    typed: Option<typed::Typed>,
    last: Last,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    None,
    /// The next name.
    Name,
    /// A `!` first: `macro_rules!`.
    Bang,
}

#[derive(Clone, PartialEq)]
struct Waiting {
    scope: usize,
    depth: u32,
    angle: i32,
    /// Its keyword's name has been declared: `type Name`.
    named: bool,
}

/// A scope's brackets or a list, and where its marks have got to.
#[derive(Clone, PartialEq)]
struct Frame {
    mark: Mark,
    /// The depth of the names it marks.
    depth: u32,
    /// For [`Mark::First`] and the marks like it: a new item has begun.
    first: bool,
    /// An item that opens with a bracket or a value has no first name: `(a, { b })`.
    strict: bool,
    /// For [`Mark::After`]: its word has been read.
    after: bool,
    /// A closure's parameters, closed by the next `|` at its depth.
    closure: bool,
    /// The depth outside the scope's own bracket: it ends when the code is back there.
    base: u32,
    /// How deep inside `<>`: the `,` of `Map<K, V>` begins no item.
    angle: i32,
    /// A list's: the mark of an object assigned in it, `const config = { verbose: true }`.
    object: Option<Mark>,
    /// Parentheses that may be a function's: the names they hold, until what follows says.
    tentative: Option<Tentative>,
}

impl Frame {
    fn new(mark: Mark, depth: u32, base: u32) -> Frame {
        Frame {
            strict: matches!(mark, Mark::Params | Mark::Members | Mark::Keys),
            mark,
            depth,
            first: true,
            after: false,
            closure: false,
            base,
            angle: 0,
            object: None,
            tentative: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Member {
    range: TextRange,
    /// A keyword: a name only as a key is written, `{ do: "up" }`.
    reserved: bool,
    /// An object's key, which waits for the object to close.
    key: bool,
    depth: u32,
}

#[derive(Clone, PartialEq)]
struct Tentative {
    names: Vec<TextRange>,
    /// The last thing the brackets held at their depth was a name of `names`: in a language
    /// whose parameters name a type first, the word after it is the parameter, `(int count) =>`.
    named_last: bool,
    /// A name came right before the `(`: a method's `area(scale) {`, and not `if (x) {`.
    named: bool,
    /// The name was a member's: a method's signature, `area(scale: number);`.
    member: bool,
}

#[derive(Clone, PartialEq)]
struct Closed {
    /// The depth of its `(`.
    depth: u32,
    names: Vec<TextRange>,
    named: bool,
    member: bool,
    /// A `:` followed: a return type, `(a): string =>`.
    typed: bool,
    /// Nothing has followed the `:` yet: a `{` now is the return type's object, `(): { a: T }`.
    fresh: bool,
}

/// What the declarer is told of, for what waits on the next one: a member's name, the names of
/// parentheses closed.
#[derive(Clone, Copy)]
enum Event<'m> {
    Word,
    Mark(&'m str),
    Open(char),
    Close,
    Value,
}

/// What follows closed parentheses made of their names.
enum Then {
    Keep,
    Declare,
    Drop,
}

#[derive(Clone, Copy, PartialEq)]
enum Last {
    Nothing,
    Word {
        range: TextRange,
        variable: bool,
        depth: u32,
        reserved: bool,
        /// After `::` or `->`: a member, `self::$cache`, and not a name of its own.
        accessed: bool,
        /// One of `skip`: `async`, `mut`.
        skip: bool,
    },
    Mark {
        access: bool,
    },
    Open,
    /// A closing bracket, or a literal: what a value ends with.
    Value,
    /// A name and its generics: `area<T>`.
    Generic,
}

impl<'a> Declarer<'a> {
    pub(crate) fn new(
        rules: &'a Declare,
        words: &'a FxHashMap<Box<str>, Word>,
        language: u16,
    ) -> Declarer<'a> {
        Declarer {
            rules: Shared(rules),
            words: Shared(words),
            language,
            pending: Pending::None,
            held: None,
            pattern: false,
            path: None,
            waiting: Vec::new(),
            frames: Vec::new(),
            lists: Vec::new(),
            member: None,
            keys: None,
            closed: None,
            ternaries: Vec::new(),
            generic: None,
            assigned: None,
            colon: None,
            type_start: None,
            began: 0,
            typed: rules.typed.as_ref().map(typed::Typed::new),
            last: Last::Nothing,
        }
    }

    fn declare(&self, range: TextRange, out: &mut Vec<Token>) {
        out.push(Token {
            range,
            kind: Kind::Declaration,
            language: self.language,
        });
    }

    /// A word at `depth`; `modifies` when another word follows it, which a word of `skip` must
    /// have to be read past: `static count`, but `const set = ...` declares `set`.
    pub(crate) fn word(
        &mut self,
        range: TextRange,
        word: &str,
        variable: bool,
        depth: u32,
        modifies: bool,
        out: &mut Vec<Token>,
    ) {
        // One lookup a word: most words are no keyword of any rule.
        let known = if variable {
            None
        } else {
            self.words.0.get(word)
        };
        if let Some(held) = self.held.take()
            && !known.is_some_and(|known| known.not_before)
        {
            self.declare(held, out);
        }
        // `{ ... } as const`: what follows the object makes it an expression's.
        self.settle_keys(known.is_some_and(|known| known.type_start), out);
        self.settle(Event::Word, depth, out);
        // A word where a type is, `as const`, is no keyword.
        let typed = self.type_start == Some(depth);
        self.began = 0;
        let reserved = known.is_some_and(|known| known.reserved);
        let skip = modifies && known.is_some_and(|known| known.skip);
        if let Some(typed) = &mut self.typed {
            let role = if known.is_some_and(|known| known.after || known.path) {
                typed::Role::Tag
            } else if reserved {
                typed::Role::Reserved
            } else if known.is_some_and(|known| known.skip) {
                // `private:` as much as `private int`.
                typed::Role::Modifier
            } else {
                typed::Role::Name
            };
            let said = typed::Said {
                role,
                opens: known.is_some_and(|known| known.opens),
                ends: known.is_some_and(|known| known.ends),
                primitive: known.is_some_and(|known| known.primitive),
                class: known.is_some_and(|known| known.class),
                template: known.is_some_and(|known| known.template),
                parameter: known.is_some_and(|known| known.parameter),
                operator: known.is_some_and(|known| known.operator_name),
            };
            if let Some(name) = typed.word(range, said, depth) {
                self.declare(name, out);
            }
        }
        // A keyword after `::` or `->` is a name: `Foo::class`.
        let accessed = matches!(self.last, Last::Mark { access: true });
        self.last = Last::Word {
            range,
            variable,
            depth,
            reserved,
            accessed,
            skip,
        };
        self.assigned = None;
        self.colon = None;
        // `as { id: string }`: a type follows.
        self.type_start = known.is_some_and(|known| known.type_start).then_some(depth);
        if self.path == Some(depth) && !variable {
            if !reserved {
                self.declare(range, out);
            }
            return;
        }
        self.path = None;
        if self.pending == Pending::Name {
            if skip {
                return;
            }
            self.pending = Pending::None;
            if !reserved {
                // A list's first name is its keyword's: `let a = 1, b = 2`.
                for list in self.lists.iter_mut().filter(|list| list.depth == depth) {
                    list.first = false;
                }
                for waiting in self.waiting.iter_mut().filter(|w| w.depth == depth) {
                    waiting.named = true;
                }
                if self.pattern {
                    self.held = Some(range);
                } else {
                    self.declare(range, out);
                }
                return;
            }
        }
        let mut declared = false;
        let mut pattern = false;
        let mut member = false;
        let mut key = false;
        let types_first = self.typed.is_some();
        for frame in self
            .frames
            .iter_mut()
            .chain(self.lists.iter_mut())
            .filter(|frame| frame.depth == depth)
        {
            match &frame.mark {
                Mark::Variables if variable => declared = true,
                // `(int count) =>`: the word after a type is the parameter.
                Mark::Params
                    if types_first
                        && !skip
                        && frame
                            .tentative
                            .as_ref()
                            .is_some_and(|tentative| tentative.named_last) =>
                {
                    if let Some(tentative) = &mut frame.tentative
                        && let Some(last) = tentative.names.last_mut()
                    {
                        *last = range;
                    }
                }
                Mark::First | Mark::Params if frame.first => {
                    // `|mut total|`: read past to the name.
                    if skip {
                        continue;
                    }
                    frame.first = false;
                    if !variable && !reserved {
                        match &mut frame.tentative {
                            Some(tentative) => {
                                tentative.names.push(range);
                                tentative.named_last = true;
                            }
                            None => {
                                declared = true;
                                // `|PackError(why)|` is a pattern's, `|name|` a name.
                                pattern |= frame.closure;
                            }
                        }
                    }
                }
                Mark::Members | Mark::Keys if frame.first => {
                    member |= !variable;
                    key |= matches!(frame.mark, Mark::Keys);
                    // `static count`, `get size()`: read past to the name, unless it is the name,
                    // `get(key)`, which what follows says.
                    if !skip {
                        frame.first = false;
                    }
                }
                Mark::Keywords(keywords) if !variable && keywords.iter().any(|k| &**k == word) => {
                    self.pending = Pending::Name;
                }
                Mark::After(after) if !variable && &**after == word => frame.after = true,
                Mark::After(_) if frame.after && !reserved => declared = true,
                _ => {}
            }
        }
        if declared {
            if pattern {
                self.held = Some(range);
            } else {
                self.declare(range, out);
            }
            return;
        }
        if member {
            self.member = Some(Member {
                range,
                reserved,
                key,
                depth,
            });
            return;
        }
        if variable || accessed || typed {
            return;
        }
        let Some(known) = known else {
            return;
        };
        if known.after || !known.scopes.is_empty() {
            // A new declaration after a named one: a scope still waiting at this depth for its
            // `{` is none, as `type Name = Other` with no `;` before `function f() {`. Before the
            // name, it is the same declaration's: `enum class Color {`.
            let scopes = &self.rules.scopes;
            self.waiting.retain(|waiting| {
                waiting.depth != depth || !waiting.named || scopes[waiting.scope].open != '{'
            });
        }
        if known.after {
            if known.path {
                self.path = Some(depth);
            } else {
                self.pending = Pending::Name;
                self.pattern = known.pattern;
            }
        } else if known.bang {
            self.pending = Pending::Bang;
            self.pattern = false;
        }
        self.began = known.scopes.len();
        for &scope in &known.scopes {
            self.waiting.push(Waiting {
                scope,
                depth,
                angle: 0,
                named: false,
            });
        }
        for &index in &known.lists {
            let list = &self.rules.lists[index];
            let mut frame = Frame::new(list.mark.clone(), depth, depth);
            frame.strict |= matches!(list.mark, Mark::First);
            frame.object = list.object.clone();
            self.lists.push(frame);
        }
    }

    /// A mark at `depth`; `tight` when nothing is between it and what came before, as the `<`
    /// of generics is written, `Map<K, V>`, and not a comparison's, `a < b`.
    pub(crate) fn mark(&mut self, mark: &str, depth: u32, tight: bool, out: &mut Vec<Token>) {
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
        // `enum Kind KINDS[2] = {`: a mark that says the word named no scope.
        let scopes = &self.rules.scopes;
        self.waiting.retain(|waiting| {
            waiting.depth != depth || !scopes[waiting.scope].cancel.iter().any(|c| &**c == mark)
        });
        // A keyword followed as a name is, `{ type: "card" }`, `item.class`, begins nothing.
        if matches!(mark, ":" | "," | "." | "?." | "?:" | "?" | "=") {
            let began = std::mem::take(&mut self.began);
            self.waiting.truncate(self.waiting.len() - began);
        }
        self.began = 0;
        let skip_mark = self.rules.skip_marks.iter().any(|skip| &**skip == mark);
        self.last = Last::Mark {
            access: matches!(mark, "::" | "->" | "?->" | "." | "?."),
        };
        match self.pending {
            Pending::Bang if mark.starts_with('!') => self.pending = Pending::Name,
            // `function &name()`, `function* name()`: still the name to come.
            Pending::Name if skip_mark => {}
            _ => self.pending = Pending::None,
        }
        if self.path == Some(depth) && matches!(mark, "\\" | "::") {
            return;
        }
        self.path = None;
        let named = mark.starts_with(':') && !mark.starts_with("::");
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
        // `<` opens generics only written tight; `=>`, `>=` and `->` close none.
        let opens = if tight {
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
                if frame.angle == 0 {
                    frame.first = true;
                }
            } else if mark == ";" && matches!(frame.mark, Mark::Members) {
                frame.first = true;
                frame.angle = 0;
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
            } else if mark.starts_with('&') {
                // `|&other|` is a pattern's, which a name alone is not.
                frame.first = false;
            }
        }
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
    }

    /// The end of the code: a pattern's name still held is declared, and an object's keys.
    pub(crate) fn finish(&mut self, out: &mut Vec<Token>) {
        if let Some(held) = self.held.take() {
            self.declare(held, out);
        }
        self.settle_keys(false, out);
    }
}
