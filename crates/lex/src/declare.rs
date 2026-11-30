//! Which names a file declares, from the words and marks of its code as the scanner reads them,
//! by its language's `[declare]` rules: the name after a keyword, the names a scope's brackets
//! hold, the names of a list up to its `;`, a variable assigned to, and the parameters of a
//! function that no keyword names, `(a, b) => a`, known by what follows their `)`.

use orthra_text::{TextRange, TextSize};
use rustc_hash::FxHashMap;

use crate::{
    Token,
    rules::{Declare, Mark, Word},
};

mod brackets;
mod follows;
mod items;
mod layout;
mod marks;
mod shift;
mod statement;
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
    /// A keyword's name, its depth, and whether it is a keyword itself, declared unless a mark of
    /// `qualified` follows it: then the name after the mark is the keyword's, `function M.greet`,
    /// `def self.run`.
    qualifier: Option<(TextRange, u32, bool)>,
    /// The pending name is a member's, declared only after an object: see `members`.
    object_member: bool,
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
    /// The statement being read, for a language with `[declare.statements]`.
    statement: Option<statement::Statement>,
    /// The blocks of the layout, for a language whose statements end by it.
    layout: Option<layout::Layout>,
    /// The next word is read past by what lists names: an annotation's, `@SerializedName`.
    read_past: bool,
    /// For a language of `forms`: where the form being read is.
    form: Form,
    last: Last,
}

/// What a form is told of.
#[derive(Clone, Copy)]
enum FormToken<'t> {
    Name(TextRange),
    Mark(&'t str),
    Open(char),
    Other,
}

/// Where a form of a language of `forms` is: Erlang's function, `greet(Name) -> ok.`
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    /// The language has no forms, or the form has begun.
    Within,
    /// One ended, or none has begun: a name now may be a function's.
    Ended,
    /// The name right after the end, a function's if its bracket follows.
    Named(TextRange),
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
    /// For a scope of `again`: its bracket has opened once, and the name read since, which the
    /// next declares, `func (r *T) Name(`.
    entered: bool,
    name: Option<TextRange>,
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
    /// A list's rule, when a mark of it ends it: a lambda's parameters at its `:`.
    until: Option<usize>,
    /// For [`Mark::Fields`]: the line is a method's, whose brackets hold names.
    method: bool,
    /// A string at its names' depth is skipped: a struct's tags.
    strings: bool,
    /// Its bracket is a `<`, at the depth of its names, and it ends at the `>` that closes it:
    /// generic parameters, `struct Box<T>`.
    angled: bool,
    /// Parentheses that may be a function's: the names they hold, until what follows says.
    tentative: Option<Tentative>,
    /// The scope it is of, whose `unnamed` it holds a name to.
    scope: Option<usize>,
}

impl Frame {
    fn new(mark: Mark, depth: u32, base: u32) -> Frame {
        Frame {
            strict: matches!(
                mark,
                Mark::Params
                    | Mark::Members
                    | Mark::Keys
                    | Mark::Names
                    | Mark::Fields
                    | Mark::Lines
            ),
            mark,
            depth,
            first: true,
            after: false,
            closure: false,
            base,
            angle: 0,
            object: None,
            until: None,
            method: false,
            strings: false,
            angled: false,
            tentative: None,
            scope: None,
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
    /// For [`Mark::Names`]: an item had a type after its name, `(a, b int)`.
    typed: bool,
}

impl Tentative {
    fn empty() -> Tentative {
        Tentative {
            names: Vec::new(),
            named_last: false,
            named: false,
            member: false,
            typed: false,
        }
    }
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
        /// One of `postfix`, which ends a type as a word does: GraphQL's `String!`.
        postfix: bool,
        /// A `,`, after which a newline goes on with the line: `attr_reader :a,` and `:b`.
        comma: bool,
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
            qualifier: None,
            object_member: false,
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
            statement: rules.statements.as_ref().map(statement::Statement::new),
            layout: rules
                .statements
                .as_ref()
                .filter(|statements| statements.ends == crate::rules::Ends::Layout)
                .map(|_| layout::Layout::default()),
            read_past: false,
            form: if rules.forms.is_some() {
                Form::Ended
            } else {
                Form::Within
            },
            last: Last::Nothing,
        }
    }

    /// A token at `depth` for the forms: a name right after a form's end is held, the end of one
    /// ends it, and anything else is within it.
    fn form(&mut self, token: FormToken<'_>, depth: u32, out: &mut Vec<Token>) {
        let Some((ends, open)) = &self.rules.forms else {
            return;
        };
        self.form = match (self.form, token) {
            (_, FormToken::Mark(mark)) if depth == 0 && mark == &**ends => Form::Ended,
            (Form::Ended, FormToken::Name(range)) if depth == 0 => Form::Named(range),
            (Form::Named(range), FormToken::Open(bracket)) if bracket == *open => {
                items::declared(out, range, self.language);
                Form::Within
            }
            _ => Form::Within,
        };
    }

    fn declare(&self, range: TextRange, out: &mut Vec<Token>) {
        items::declared(out, range, self.language);
    }

    /// Whether a block of the layout waits for its first token, which the scanner then says
    /// with [`Declarer::token`].
    pub(crate) fn layout_opening(&self) -> bool {
        self.layout.as_ref().is_some_and(layout::Layout::opening)
    }

    /// A token at `start` that is no comment, a bracket or a literal as well as a word: the first
    /// after a keyword of the layout opens its block, `where (chunk, rest) = ...`.
    pub(crate) fn token(&mut self, start: TextSize, depth: u32) {
        if let Some(layout) = &mut self.layout
            && layout.word(start, depth)
            && let Some(statement) = &mut self.statement
        {
            statement.enter(depth);
            statement.context = layout.context();
        }
    }

    /// The names the statement opened with, declared.
    fn declare_statement(&mut self, out: &mut Vec<Token>) {
        let Some(statement) = &mut self.statement else {
            return;
        };
        let names = std::mem::take(&mut statement.names);
        for &name in &names {
            self.declare(name, out);
        }
        if let Some(statement) = &mut self.statement {
            statement.names = names;
            statement.names.clear();
        }
    }

    /// A comment, which only a statement's doc minds.
    pub(crate) fn comment(&mut self) {
        if let Some(statement) = &mut self.statement {
            statement.comment();
        }
    }

    /// The next word is an annotation's name, which nothing lists: `@SerializedName("boy") MALE`.
    pub(crate) fn read_past_next(&mut self) {
        self.read_past = true;
    }

    /// Whether a string that comes now, alone, is a doc.
    pub(crate) fn doc_due(&self) -> bool {
        self.statement
            .as_ref()
            .is_some_and(statement::Statement::doc)
    }

    /// A word at `depth`; `modifies` when another word follows it, which a word of `skip` must
    /// have to be read past: `static count`, but `const set = ...` declares `set`; `spaced` when
    /// a space comes before it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn word(
        &mut self,
        range: TextRange,
        word: &str,
        variable: bool,
        depth: u32,
        modifies: bool,
        spaced: bool,
        out: &mut Vec<Token>,
    ) {
        self.form(
            if variable {
                FormToken::Other
            } else {
                FormToken::Name(range)
            },
            depth,
            out,
        );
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
        self.settle_qualifier(out);
        // `{ ... } as const`: what follows the object makes it an expression's.
        self.settle_keys(known.is_some_and(|known| known.type_start), out);
        self.settle(Event::Word, depth, out);
        // A word where a type is, `as const`, is no keyword.
        let typed = self.type_start == Some(depth);
        self.began = 0;
        let reserved = known.is_some_and(|known| known.reserved);
        let skip = (modifies && known.is_some_and(|known| known.skip))
            || std::mem::take(&mut self.read_past);
        if let Some(statement) = &mut self.statement
            && variable
        {
            // `$stdout = STDERR`, `echo $name`: a variable is a value, no name a statement assigns.
            statement.value(depth);
        } else if let Some(statement) = &mut self.statement {
            // The first word of a block of the layout begins its statements.
            if let Some(layout) = &mut self.layout
                && layout.word(range.start(), depth)
            {
                statement.enter(depth);
                statement.context = layout.context();
            }
            let declare = self.rules;
            let rules = declare.statements.as_ref();
            let listed = |list: Option<&Vec<Box<str>>>| {
                list.is_some_and(|list| list.iter().any(|listed| &**listed == word))
            };
            let said = statement::Said {
                reserved,
                head: known.is_some_and(|known| known.head),
                documented: known.is_some_and(|known| known.documented),
                single: known.is_some_and(|known| known.single),
                capitalized: word.starts_with(char::is_uppercase),
                modifier: known.is_some_and(|known| known.skip),
                opens: listed(rules.map(|rules| &rules.methods)).then(|| layout::Context {
                    methods: true,
                    signatures: listed(rules.map(|rules| &rules.signatures)),
                }),
            };
            // What the block a keyword of the layout opens holds: the statement's, before the
            // keyword begins another, `instance Show Color where`.
            let opener = statement.opener;
            if statement.word(range, said, depth) {
                self.declare_statement(out);
            }
            if let Some(layout) = &mut self.layout
                && listed(rules.map(|rules| &rules.layout))
            {
                layout.open(opener.unwrap_or_default());
            }
        }
        // `| Circle of float` and then `member this.Area`: a word that ends a list.
        let lists = &self.rules.lists;
        self.lists.retain(|list| {
            list.depth != depth
                || list
                    .until
                    .is_none_or(|index| !lists[index].ends.iter().any(|end| &**end == word))
        });
        self.item_word(range, reserved, variable, depth, out);
        // `type Name func(`: a scope of `next` is none after a word.
        let scopes = &self.rules.scopes;
        self.waiting
            .retain(|w| w.depth != depth || !scopes[w.scope].next);
        // `func (r *T) Name(`: a name between a scope's brackets, which the next declares.
        for waiting in self.waiting.iter_mut().filter(|w| w.depth == depth) {
            waiting.name = (waiting.entered && !waiting.named && !reserved).then_some(range);
        }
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
                capital: word.starts_with(char::is_uppercase),
            };
            if let Some(name) = typed.word(range, said, depth) {
                self.declare(name, out);
            }
        }
        // A keyword after `::` or `->` is a name: `Foo::class`; not spaced from a `.`, as
        // Python's `from . import` is.
        let accessed = matches!(self.last, Last::Mark { access: true, .. }) && !spaced;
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
            // `def self.run`, `class Rack::Builder`: the name may be a qualifier's; a keyword
            // that names its own, `local function greet`, is none.
            let keyword = known.is_some_and(|known| known.after || !known.scopes.is_empty());
            if !self.rules.qualified.is_empty() && !self.pattern && !variable && !keyword {
                for waiting in self.waiting.iter_mut().filter(|w| w.depth == depth) {
                    waiting.named |= !reserved;
                }
                // `static member Create`: a member's name with no object before it is no
                // declaration of these rules, as one that is a keyword is none.
                let member = std::mem::take(&mut self.object_member);
                self.qualifier = Some((range, depth, reserved || member));
                return;
            }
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
        let scopes = &self.rules.scopes;
        // `set(CMAKE_CXX_STANDARD 17)`: a name the frame's scope leaves to somebody else.
        let unnamed = |frame: &Frame| {
            frame.scope.is_some_and(|scope| {
                scopes[scope]
                    .unnamed
                    .iter()
                    .any(|prefix| word.starts_with(&**prefix))
            })
        };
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
                    if !variable && !reserved && !unnamed(frame) {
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
                self.object_member = known.member;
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
                entered: false,
                name: None,
            });
        }
        for &index in &known.lists {
            let list = &self.rules.lists[index];
            let mut frame = Frame::new(list.mark.clone(), depth, depth);
            frame.strict |= matches!(list.mark, Mark::First);
            frame.object = list.object.clone();
            frame.until = (list.until.is_some() || !list.ends.is_empty()).then_some(index);
            frame.strings = list.strings;
            self.lists.push(frame);
        }
    }

    /// The keyword's name held as a qualifier's, declared now that no mark of `qualified`
    /// followed it; a keyword is none.
    fn settle_qualifier(&mut self, out: &mut Vec<Token>) {
        if let Some((range, _, reserved)) = self.qualifier.take()
            && !reserved
        {
            self.declare(range, out);
        }
    }

    /// The end of the code: a pattern's name still held is declared, and an object's keys.
    pub(crate) fn finish(&mut self, out: &mut Vec<Token>) {
        if let Some(held) = self.held.take() {
            self.declare(held, out);
        }
        self.settle_qualifier(out);
        self.settle_keys(false, out);
    }
}
