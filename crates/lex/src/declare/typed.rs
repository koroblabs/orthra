//! Names declared after their type, `int count = 0`, `char *name`, `List<User> users`: a
//! language whose declarations name the type first, C's, Java's, C#'s.
//!
//! A type begins where a declaration may: at a statement's start, a parameter's, after a
//! modifier, `static`, or an annotation, `@Override`. It runs over its words, `unsigned long`,
//! its paths, `std::vector` and `Map.Entry`, its generics, `<String, Integer>`, its brackets,
//! `String[]`, and its pointer marks, `*` and `&`. The word after it is a candidate name,
//! declared when what follows ends a declarator, `=`, `;`, `,`, `:`, `(`, `[`, `{` or `)`; a word
//! that follows instead was the type's, `unsigned long count`, and is the candidate then.

use orthra_text::TextRange;

use crate::rules::Typed as Rules;

/// What a word is to a type, and what else its rules say of it.
#[derive(Clone, Copy)]
pub(super) struct Said {
    pub(super) role: Role,
    /// Its `(` opens declarations: `for`.
    pub(super) opens: bool,
    /// A name before it is declared: `item in items`.
    pub(super) ends: bool,
    /// One of the language's own types: `void`.
    pub(super) primitive: bool,
    /// Its tag's `{` opens a class's members, where `Widget(int size)` is a constructor.
    pub(super) class: bool,
    /// Its `<...>` lists a declaration's type parameters: `template`.
    pub(super) template: bool,
    /// A type parameter's name follows it in a template's `<...>`: `typename`, `class`.
    pub(super) parameter: bool,
    /// What follows it up to its `(` is an operator's name: `operator+=`.
    pub(super) operator: bool,
    /// It begins with a capital letter.
    pub(super) capital: bool,
}

/// What a word is to a type.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    /// A keyword: what follows it is an expression, `return total`.
    Reserved,
    /// A modifier, `static`, `const`: a type may begin after it.
    Modifier,
    /// A keyword whose name is declared by its own rule, `struct point`: that name is a type.
    Tag,
    Name,
}

#[derive(Default, Clone, PartialEq)]
pub(super) struct Typed {
    /// The depth at which the next word begins a type.
    start: Option<u32>,
    /// The depth at which a type has just ended: the next word there may be its name.
    end: Option<u32>,
    /// A name after a type, decided by what follows it.
    candidate: Option<(TextRange, u32)>,
    /// The next word is a tag's name, and a type: `struct point`.
    tag: bool,
    /// The type that ended was a tag's: `record Point(int x)` lists parameters.
    tagged: bool,
    /// The depth of a declaration in the statement: a `,` there begins another, `int a, b`.
    declared: Option<u32>,
    /// The depths of the parameter lists open, where a `,` begins a parameter and its type.
    params: Vec<u32>,
    /// Generics: their depth, how deep inside `<>`, and whether they came where a type begins,
    /// `public <T> T first()`, rather than after one.
    angle: Option<(u32, i32, bool)>,
    /// `String[]`: the depth of a `[` after a type, which ends the type again when it closes.
    array: Option<u32>,
    /// `[[nodiscard]]`, `[Serializable]`: the depth of a `[` where a type begins, after which one
    /// still may.
    attribute: Option<u32>,
    /// `int (*handler)(int)`: the depth inside a `(` right after a type, where a `*` goes on with
    /// the type.
    pointer: Option<u32>,
    /// The next `(` opens declarations: after `for`, `catch`.
    opens: bool,
    /// The last mark joined a path: the next word goes on with the type.
    path: bool,
    /// `@Override`: the depth at which the next word is an annotation's name.
    annotation: Option<u32>,
    /// The depth of an annotation's name just read, whose `(` holds its arguments.
    annotated: Option<u32>,
    /// The depth of an annotation's arguments, after which a type may begin.
    arguments: Option<u32>,
    /// The depths of `{` opened after a type, `struct point {`: when one closes, the type ends.
    bodies: Vec<u32>,
    /// A directive's line, `#define`: a type may begin on the next line.
    directive: bool,
    /// A `\` ended the line: the directive goes on.
    continued: bool,
    /// The last thing read closed a bracket: a `:` after it begins a constructor's initializers,
    /// `Widget() : size(0) {}`, and no declaration.
    closed: bool,
    /// The depth inside a macro's parameters, `#define MAX(a, b)`: each name there is one.
    macro_params: Option<u32>,
    /// `Array(Node) nodes`, `__attribute__((unused)) int x`: the depth of a `(` right after a
    /// type's first word, after whose `)` the type ends, unless what it held declared a name.
    called: Option<u32>,
    /// `void (*handler)(int code)`: the depth of a pointer's parentheses that declared a name,
    /// after which a `(` lists its parameters.
    pointed: Option<u32>,
    /// The type ended at a call's `)`: a name then called too, `ASSERT(a)` and `ASSERT(b)` on
    /// the next line, is a statement's macro and no function.
    after_call: bool,
    /// A name and its `(`, waiting for what the brackets begin with: a `*` makes them a
    /// pointer's, `void (*handler)`, and anything else a function's parameters.
    opened: Option<(TextRange, u32)>,
    /// The last word was one of the language's own types, `void`, after which even a `(`
    /// written against it is a pointer's: `void(*handler)(int)`.
    primitive: bool,
    /// The word a type began with, and its depth: in a class's body, `Widget(int size)` is a
    /// constructor's, whose parameters are declared.
    first: Option<(TextRange, u32)>,
    /// A tag's keyword was read at this depth, and whether a class's: its `{` opens a body.
    heading: Option<(u32, bool)>,
    /// The depths of a class's bodies open.
    classes: Vec<u32>,
    /// `template`: the depth at which its `<...>` lists type parameters.
    template: Option<u32>,
    /// The type's name is a path, `Cursor<A>::step`: its `(` lists parameters, and it is the
    /// definition of a name declared elsewhere.
    qualified: bool,
    /// Inside a template's `<...>`, after `typename`: the next name is a type parameter.
    parameter: bool,
    /// Inside a template's `<...>`: the last word was a type's, after which a name is a value
    /// parameter's, `template <int Count>`, and whether a `::` followed it, `std::size_t N`.
    valued: bool,
    pathed: bool,
    /// `operator+=`: the depth at which an operator's name runs to its `(`.
    operator: Option<u32>,
    /// `[&](int depth)`: the depth of a `]` just closed, after which a `(` lists a lambda's
    /// parameters.
    captured: Option<u32>,
    /// A constructor's name is declared, as Java's query declares it.
    constructors: bool,
    /// A declaration's type parameters are declared, `class Box<T>`, as C#'s query declares them.
    type_parameters: bool,
    /// A type begins capitalized, or with one of `keywords`: Groovy's.
    capitalized: bool,
    /// A tag's body ends its declaration, and a statement begins after it: Java's.
    bodies_end: bool,
    /// The `<...>` open lists a tag's type parameters: `class Pair<K, V>`.
    listing: bool,
    /// A name held through its generics, `Collect<K>(`, and whether a parameter's name is next
    /// in them: after their `<` or a `,`.
    held: Option<(TextRange, u32)>,
    item: bool,
}

impl Typed {
    pub(super) fn new(rules: &Rules) -> Typed {
        Typed {
            start: Some(0),
            constructors: rules.constructors,
            type_parameters: rules.type_parameters,
            capitalized: rules.capitalized,
            bodies_end: rules.bodies_end,
            ..Typed::default()
        }
    }

    /// The positions it holds, each with its depth.
    pub(super) fn ranges_mut(&mut self) -> impl Iterator<Item = &mut (TextRange, u32)> {
        [
            &mut self.candidate,
            &mut self.opened,
            &mut self.first,
            &mut self.held,
        ]
        .into_iter()
        .flatten()
    }

    /// Whether a newline can end what is read: a directive's line.
    pub(super) fn reads_lines(&self) -> bool {
        self.directive
    }

    /// Whether the brackets open at `depth` are a parameter list these rules read.
    pub(super) fn lists(&self, depth: u32) -> bool {
        self.params.last() == Some(&depth)
    }

    fn clear(&mut self) {
        self.start = None;
        self.end = None;
        self.candidate = None;
        self.tagged = false;
        self.path = false;
        self.after_call = false;
        self.qualified = false;
    }

    /// A word; what it declares: a candidate name that a word of `ends` follows, `item in items`.
    pub(super) fn word(&mut self, range: TextRange, said: Said, depth: u32) -> Option<TextRange> {
        let Said {
            role,
            opens,
            ends,
            primitive,
            class,
            template,
            parameter,
            operator,
            capital,
        } = said;
        self.closed = false;
        self.primitive = primitive;
        self.template = template.then_some(depth);
        self.pointed = None;
        self.captured = None;
        let opened = self.function(depth);
        if self.annotation == Some(depth) {
            self.annotation = None;
            self.annotated = Some(depth);
            self.start = Some(depth);
            return opened;
        }
        self.annotated = None;
        if let Some((at, _, template)) = self.angle
            && at <= depth
        {
            // `template <typename T>`: a type parameter's name.
            if template && at == depth && std::mem::take(&mut self.parameter) {
                self.valued = false;
                return Some(range);
            }
            self.parameter = template && parameter;
            // `template <int Count>`, `template <std::size_t N>`: a value parameter's, after its
            // type.
            if template && at == depth && !parameter {
                let named = std::mem::take(&mut self.valued)
                    && !std::mem::take(&mut self.pathed)
                    && role == Role::Name;
                // A type's name, `int` or `size_t`, and not a keyword: `<E extends Element>`.
                self.valued = !named && role == Role::Name;
                if named {
                    return Some(range);
                }
            }
            // `class Box<T>`, `Collect<K>(`: a declaration's own; a variance before it, `<in T>`,
            // is read past.
            if at == depth && self.item && role == Role::Name {
                self.item = false;
                return Some(range);
            }
            if !matches!(role, Role::Reserved | Role::Modifier) {
                self.item = false;
            }
            return opened;
        }
        if self.operator == Some(depth) {
            return opened;
        }
        if operator && self.end == Some(depth) {
            self.candidate = None;
            self.first = None;
            self.operator = Some(depth);
            return opened;
        }
        if self.macro_params == Some(depth) {
            self.candidate = Some((range, depth));
            return None;
        }
        // A directive's line is raw text, but for the name it defines and a macro's parameters.
        if self.directive {
            let tag = std::mem::take(&mut self.tag);
            self.clear();
            if tag || role == Role::Tag {
                self.tag = role == Role::Tag;
                if tag {
                    self.end = Some(depth);
                    self.tagged = true;
                }
            }
            return None;
        }
        if ends
            && let Some((name, at)) = self.candidate.take()
            && at == depth
        {
            self.clear();
            return Some(name);
        }
        match role {
            Role::Reserved => {
                self.clear();
                self.tag = false;
                self.opens = opens;
                // `throws X, Y {`: a keyword ends the declaration whose next names follow a `,`.
                self.declared = None;
                // `using var reader = open()`: a word whose `(` opens declarations may begin one
                // itself, as `using (var reader = open())` does.
                if opens {
                    self.start = Some(depth);
                }
                return opened;
            }
            Role::Modifier => {
                // `char const *name` keeps its type; `static int` begins one.
                if self.end != Some(depth) {
                    self.start = Some(depth);
                }
                self.candidate = None;
                return opened;
            }
            Role::Tag => {
                self.clear();
                self.tag = true;
                self.heading = Some((depth, class));
                return opened;
            }
            Role::Name => {}
        }
        if std::mem::take(&mut self.tag) {
            self.clear();
            self.end = Some(depth);
            self.tagged = true;
            return opened;
        }
        if std::mem::take(&mut self.path) {
            self.end = Some(depth);
            self.tagged = false;
            return opened;
        }
        if self.end == Some(depth) {
            // After a type, this may be its name; one held before it was the type's.
            if self.candidate.is_some() {
                self.after_call = false;
            }
            self.candidate = Some((range, depth));
            self.first = None;
            self.tagged = false;
            return opened;
        }
        if self.start == Some(depth) {
            self.start = None;
            // `println message` is a call, where a type is written capitalized: Groovy's.
            if self.capitalized && !capital && !primitive {
                return opened;
            }
            self.end = Some(depth);
            self.after_call = false;
            self.first = Some((range, depth));
            return opened;
        }
        self.clear();
        opened
    }

    /// The function name waiting for what its brackets at `depth` begin with, declared by
    /// anything but a `*`.
    fn function(&mut self, depth: u32) -> Option<TextRange> {
        match self.opened {
            Some((name, at)) if at + 1 == depth => {
                self.opened = None;
                Some(name)
            }
            Some((_, at)) if at + 1 > depth => {
                self.opened = None;
                None
            }
            _ => None,
        }
    }

    /// A mark; what it declares: the candidate, when the mark ends a declarator.
    pub(super) fn mark(
        &mut self,
        rules: &Rules,
        mark: &str,
        depth: u32,
        tight: bool,
    ) -> Option<TextRange> {
        let template = self.template.take() == Some(depth);
        let closed = std::mem::take(&mut self.closed);
        self.first = None;
        self.annotated = None;
        self.pointed = None;
        self.captured = None;
        // `void (*handler)`: the name before the `(` was the type's, and the brackets a pointer's.
        if let Some((_, at)) = self.opened
            && at + 1 == depth
            && mark.starts_with(['*', '^'])
        {
            self.opened = None;
            self.params.retain(|params| *params != depth);
            self.start = None;
            self.end = Some(depth);
            return None;
        }
        let opened = self.function(depth);
        // Generics are written against a name, `List<T>`, or where a type begins, `public <T>`.
        let opens = if tight || self.start == Some(depth) {
            mark.matches('<').count() as i32
        } else {
            0
        };
        let closes = if mark.contains(['=', '-']) {
            0
        } else {
            mark.matches('>').count() as i32
        };
        if let Some((at, angle, restore)) = &mut self.angle
            && *at == depth
        {
            // `std::size_t N`: a path goes on with the type.
            self.pathed = *restore && *angle == 1 && rules.paths.iter().any(|path| &**path == mark);
            self.valued &= self.pathed;
            *angle += opens - closes;
            self.item = self.item && *angle == 1 && mark == ",";
            // `Collect<K, V>(`, `class Pair<K, V>`: each parameter after a `,` is one.
            if mark == ","
                && *angle == 1
                && (self.held.is_some() || self.listing)
                && self.type_parameters
            {
                self.item = true;
            }
            if *angle <= 0 {
                self.listing = false;
                if *restore {
                    self.start = Some(depth);
                } else {
                    self.end = Some(depth);
                }
                self.angle = None;
                // `Collect<K>(`: the name again, its generics read.
                self.candidate = self.held.take();
                // `Cursor<A>::step`: the scanner reads `>::` as one mark, and the name held was a
                // path's.
                if rules
                    .paths
                    .iter()
                    .any(|path| &**path == mark.trim_start_matches('>'))
                {
                    self.candidate = None;
                    self.end = None;
                    self.path = true;
                    self.qualified = true;
                }
            }
            return opened;
        }
        if self.macro_params == Some(depth) {
            return match (mark, self.candidate.take()) {
                (",", Some((name, _))) => Some(name),
                _ => opened,
            };
        }
        if self.directive {
            if mark == "\\" {
                self.continued = true;
            }
            self.clear();
            return opened;
        }
        // `(*handler)`, `(^block)`: a function pointer's name, and not a call's `(&state)`.
        // `template <typename T>`: its parameters, and a declaration after them.
        if template && mark.starts_with('<') {
            self.clear();
            self.angle = Some((depth, mark.matches('<').count() as i32, true));
            return opened;
        }
        if self.operator == Some(depth) {
            return opened;
        }
        // `int? count`: a mark written against its type, as no ternary's `?` is.
        if tight && self.end == Some(depth) && rules.suffixes.iter().any(|s| &**s == mark) {
            return opened;
        }
        if self.pointer == Some(depth) && mark.starts_with(['*', '^']) {
            self.pointer = None;
            self.end = Some(depth);
            return opened;
        }
        self.pointer = None;
        if rules.annotation.as_deref() == Some(mark)
            && (self.start == Some(depth) || self.end.is_none())
        {
            self.annotation = Some(depth);
            return opened;
        }
        let mut declared = None;
        if let Some((name, at)) = self.candidate.take()
            && at == depth
        {
            if matches!(mark, "=" | ";" | "," | ":" | "=>") {
                declared = Some(name);
                self.declared = Some(depth);
            } else if rules.pointers.iter().any(|p| &**p == mark) {
                // `char *name` after a `,`: the candidate was the type.
                self.end = Some(depth);
                self.after_call = false;
                return opened;
            } else if opens > 0 && opens <= closes {
                // `Class<?> type`, `List<> items`: generics in one mark, after which the type
                // goes on or ends.
                self.end = Some(depth);
                self.after_call = false;
                return opened;
            } else if opens > 0 {
                self.end = None;
                self.angle = Some((depth, opens - closes, false));
                self.held = Some((name, at));
                self.item = self.type_parameters;
                return opened;
            } else if rules.paths.iter().any(|p| &**p == mark) {
                // `void Widget::draw(`: a name declared elsewhere, and its parameters here.
                self.clear();
                self.path = true;
                self.qualified = true;
                return opened;
            } else {
                // `a * b + c`: no name of a declaration.
                self.clear();
                return opened;
            }
        }
        match mark {
            // `catch (IOException | ParseException error)`: another type, and then the name.
            _ if self.end == Some(depth) && rules.unions.iter().any(|union| &**union == mark) => {
                self.clear();
                self.start = Some(depth);
            }
            "," => {
                self.clear();
                // A parameter begins with its type; a declaration's next name follows its `,`.
                if self.params.last() == Some(&depth) {
                    self.start = Some(depth);
                } else if self.declared == Some(depth) {
                    self.end = Some(depth);
                }
            }
            // `public:`, a label, a case's `case 1:`: a declaration may begin after it.
            ":" if !closed => {
                self.clear();
                self.start = Some(depth);
            }
            _ if rules.pointers.iter().any(|p| &**p == mark) => {
                if self.end != Some(depth) {
                    self.clear();
                }
            }
            _ if rules.paths.iter().any(|p| &**p == mark) => {
                let going = self.end == Some(depth);
                self.clear();
                self.path = going;
                self.qualified = going;
            }
            ";" => {
                self.clear();
                self.start = Some(depth);
                self.declared = None;
                self.heading = None;
            }
            // `Class<?> type`: generics in one mark, after which the type ends.
            _ if opens > 0 && opens <= closes && self.end == Some(depth) => {}
            _ if opens > 0
                && opens > closes
                && (self.end == Some(depth) || self.start == Some(depth)) =>
            {
                let restore = self.end != Some(depth);
                // `class Box<T>`: a tag's name, whose parameters are declared.
                let tagged = self.tagged && !restore;
                self.clear();
                self.angle = Some((depth, opens - closes, restore));
                self.item = tagged && self.type_parameters;
                self.listing = self.item;
            }
            // A directive's line, wherever the line before ended: `MACRO(x)` then `#if`.
            _ if rules.directive.as_deref() == Some(mark) => {
                self.clear();
                self.directive = true;
            }
            "\\" if self.directive => self.continued = true,
            _ => self.clear(),
        }
        declared.or(opened)
    }

    /// An opening bracket, `tight` against what came before; what it declares: the candidate, a
    /// function's, `main(`, an array's, `names[`, or one initialized, `count{0}`.
    pub(super) fn open(&mut self, bracket: char, depth: u32, tight: bool) -> Option<TextRange> {
        self.closed = false;
        let pointed = self.pointed.take() == Some(depth) || self.captured.take() == Some(depth);
        let opened = self.function(depth);
        if self.angle.is_some_and(|(at, _, _)| at <= depth) {
            return opened;
        }
        self.pointer = None;
        if bracket == '(' && self.annotated.take() == Some(depth) {
            self.arguments = Some(depth);
            self.clear();
            return opened;
        }
        self.annotated = None;
        if let Some((name, at)) = self.candidate.take()
            && at == depth
        {
            let after_call = self.after_call;
            self.clear();
            match bracket {
                // `ASSERT(a)` and then `ASSERT(b)`: a statement's macro, called again.
                '(' if after_call && tight && !self.primitive => {
                    self.called = Some(depth);
                    return opened;
                }
                // What the brackets begin with says whose they are.
                '(' => {
                    self.declared = Some(depth);
                    self.params.push(depth + 1);
                    self.start = Some(depth + 1);
                    self.opened = Some((name, depth));
                    return opened;
                }
                '{' => {
                    // `class EXPORT Widget {`: a tag's body, its name after a macro.
                    if let Some((at, class)) = self.heading.take()
                        && at == depth
                    {
                        self.bodies.push(depth);
                        if class {
                            self.classes.push(depth);
                        }
                    }
                    self.start = Some(depth + 1);
                }
                _ => {}
            }
            self.declared = Some(depth);
            return Some(name);
        }
        let ended = self.end == Some(depth);
        let tagged = self.tagged;
        let started = self.start == Some(depth);
        let opens = std::mem::take(&mut self.opens);
        let qualified = self.qualified;
        let heading = self.heading.take_if(|(at, _)| *at == depth);
        // `operator+=(size_t step)`: its parameters, and no name a query declares.
        let operator = self.operator.take() == Some(depth) && bracket == '(';
        // `Widget(int size)` right inside a class's body: a constructor.
        let constructor = self
            .first
            .take()
            .filter(|(_, at)| *at == depth && ended && depth > 0)
            .filter(|_| bracket == '(' && self.classes.last() == Some(&(depth - 1)));
        self.clear();
        // Its parameters are its own, and its name its class's, declared there unless the
        // language's rules say a constructor's is declared too.
        if let Some((name, _)) = constructor {
            self.declared = Some(depth);
            self.params.push(depth + 1);
            self.start = Some(depth + 1);
            if self.constructors {
                self.opened = Some((name, depth));
            }
            return opened;
        }
        if self.directive {
            // A function-like macro's parameters: `#define MAX(a, b)`, and not `#define X (1)`.
            if bracket == '(' && ended && tagged && tight {
                self.macro_params = Some(depth + 1);
            }
            return opened;
        }
        match bracket {
            '(' if opens || pointed || operator || (ended && (tagged || qualified)) => {
                if !opens {
                    self.params.push(depth + 1);
                }
                self.start = Some(depth + 1);
            }
            '(' if ended => {
                // `int (*handler)(int)`, `void(*handler)`, and not a call's `swap(*a, *b)`.
                if !tight || self.primitive {
                    self.pointer = Some(depth + 1);
                }
                self.called = Some(depth);
            }
            '[' if ended => self.array = Some(depth),
            '[' if started => self.attribute = Some(depth),
            '{' => {
                // A tag's body, `struct point {`, after whose `}` its declarators may follow.
                if let Some((_, class)) = heading {
                    self.bodies.push(depth);
                    if class {
                        self.classes.push(depth);
                    }
                }
                self.tag = false;
                self.start = Some(depth + 1);
            }
            _ => {}
        }
        opened
    }

    /// A closing bracket back at `depth`; what it declares: the candidate a `)` ends, a
    /// parameter's, `(int count)`.
    pub(super) fn close(&mut self, bracket: char, depth: u32) -> Option<TextRange> {
        self.closed = true;
        self.annotated = None;
        if self.angle.is_some_and(|(at, _, _)| at > depth) {
            self.angle = None;
        }
        // `void reset()`: a function's brackets that held nothing.
        let empty = match self.opened.take() {
            Some((name, at)) if at == depth => Some(name),
            Some(kept) if still_open(kept.1, depth) => {
                self.opened = Some(kept);
                None
            }
            _ => None,
        };
        let declared = match self.candidate.take() {
            Some((name, at)) if at == depth + 1 && bracket == ')' => Some(name),
            _ => None,
        }
        .or(empty);
        if self.macro_params.is_some_and(|at| at > depth) {
            self.macro_params = None;
        }
        self.params.retain(|at| *at <= depth);
        self.bodies.retain(|at| *at <= depth);
        self.classes.retain(|at| *at < depth);
        if self.heading.is_some_and(|(at, _)| at > depth) {
            self.heading = None;
        }
        if self.declared.is_some_and(|at| at > depth) {
            self.declared = None;
        }
        self.clear();
        self.pointer = None;
        let called = self.called.take_if(|at| *at >= depth) == Some(depth);
        if self.directive {
            return declared;
        }
        if bracket == ')' && declared.is_some() {
            self.pointed = Some(depth);
        } else if bracket == ')' && called {
            // `Array(Node) nodes`: what the brackets held was the type's.
            self.end = Some(depth);
            self.after_call = true;
        }
        if bracket == ']' {
            self.captured = Some(depth);
        }
        match bracket {
            ']' if self.array == Some(depth) => {
                self.array = None;
                self.end = Some(depth);
            }
            ']' if self.attribute == Some(depth) => {
                self.attribute = None;
                self.start = Some(depth);
            }
            ')' if self.arguments == Some(depth) => {
                self.arguments = None;
                self.start = Some(depth);
            }
            '}' => {
                if self.bodies.last() == Some(&depth) && !self.bodies_end {
                    // `} point_t;`: what a body's type declares.
                    self.bodies.pop();
                    self.end = Some(depth);
                } else {
                    if self.bodies.last() == Some(&depth) {
                        self.bodies.pop();
                    }
                    self.start = Some(depth);
                    self.declared = None;
                }
            }
            _ => {}
        }
        declared
    }

    /// A literal at `depth`; what it declares: a function whose parameters it begins, or an
    /// object initialized, `Widget w(5)`.
    pub(super) fn value(&mut self, depth: u32) -> Option<TextRange> {
        self.closed = false;
        self.annotated = None;
        self.pointer = None;
        self.pointed = None;
        self.captured = None;
        let opened = self.function(depth);
        if self.angle.is_none() {
            self.clear();
        }
        opened
    }

    /// A newline at `depth`: a directive's line ends, unless a `\` continues it.
    pub(super) fn newline(&mut self, depth: u32) {
        if self.directive && !std::mem::take(&mut self.continued) {
            self.directive = false;
            self.clear();
            self.start = Some(depth);
        }
    }
}

/// Whether a bracket opened at `at` is still open at `depth`, inside it.
fn still_open(at: u32, depth: u32) -> bool {
    at < depth
}
