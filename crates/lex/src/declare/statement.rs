//! A statement's first names, declared by the mark after them: Python's `a, b = 1, 2` and
//! `count: int`, Go's `value, err := parse(text)`. Where a statement ends, at a `;` or at a newline
//! the rules say ends one, and where one begins: there, after a keyword of `heads`, inside a block's
//! bracket, after a `begin` mark in a statement a keyword opened. And whether a string that comes
//! now is a doc: the first statement of a file, or of a block that a statement opened by one of
//! `docs` holds, `def area(self):` and then its string.

use orthra_text::TextRange;

use super::layout::Context;
use crate::rules::Statements;

#[derive(Clone, PartialEq)]
pub(super) struct Statement {
    /// The depth its statements are at: 0 in Python, a block's inside in Go.
    depth: u32,
    state: State,
    /// The names it opened with, while they may still be declared.
    pub(super) names: Vec<TextRange>,
    /// How many items it opened with, a name, `self.size` or `(start, end)`, each by a `,`.
    items: u32,
    /// It opened with a keyword, after which a `begin` mark begins another: `else: total = 0`.
    keyword: bool,
    /// An `assign` mark came: only another declares the names after it, `a = b = 0`.
    chained: bool,
    /// It opened with one of `docs`: `def`, `class`.
    header: bool,
    /// The last thing it held at its depth was a `begin` mark: a header's `:`.
    colon: bool,
    /// A doc may come: at a file's start, and first in the block a header opened.
    doc: bool,
    /// The doc that may come is the file's, which no comment comes before; a block's may follow
    /// comments, which are its header's.
    first: bool,
    /// What it held last ends a value, after which a newline ends it, for `Ends::Values`.
    pub(super) valued: bool,
    /// The name it opened with, alone, and then a `(` with nothing in it yet: a shell's function,
    /// `greet() {`, once the `)` closes it.
    function: Option<TextRange>,
    /// The name it opened with, alone, and then brackets, which an assign after them declares, a
    /// short function's: `area(r) = ...`.
    defined: Option<TextRange>,
    /// Its names are every name before the assign, a curried function's and its parameters'.
    curried: bool,
    /// A keyword of `heads` begins one inside brackets too.
    nested: bool,
    /// What the block it is in holds, by the layout: see `layout.rs`.
    pub(super) context: Context,
    /// It opened with one of `methods`: what the block it opens holds.
    pub(super) opener: Option<Context>,
    /// A strict or a lazy pattern's sign came: the parameter after it is a pattern's, `!acc`.
    signed: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    /// Its first word is still to come.
    Start,
    /// Items, the last a name, and whether a `,` came after it.
    Names { comma: bool },
    /// Items, the last no name, `self.size` or `rows[0]`, and whether a `.` came last.
    Item { dot: bool },
    /// A curried statement's names past a guard, waiting for the assign: `f x | x > 0 = 1`.
    Guarded,
    /// Nothing it holds now is declared.
    Off,
}

/// What a word is to a statement.
#[derive(Clone, Copy)]
pub(super) struct Said {
    pub(super) reserved: bool,
    pub(super) head: bool,
    pub(super) documented: bool,
    pub(super) single: bool,
    /// It begins with a capital: a constructor, in a curried language.
    pub(super) capitalized: bool,
    /// One of `methods`, and what the block a statement it opens opens holds.
    pub(super) opens: Option<Context>,
    /// One the rules read past, `rec`, `inline`: right after a keyword of `heads`, still the
    /// statement's start.
    pub(super) modifier: bool,
}

impl Statement {
    pub(super) fn new(rules: &Statements) -> Statement {
        Statement {
            depth: 0,
            state: State::Start,
            names: Vec::new(),
            items: 0,
            keyword: false,
            chained: false,
            header: false,
            colon: false,
            doc: !rules.docs.is_empty(),
            first: true,
            valued: false,
            function: None,
            defined: None,
            curried: rules.curried,
            nested: rules.nested,
            context: Context::default(),
            opener: None,
            signed: false,
        }
    }

    /// A comment: the file's first statement is no doc after it.
    pub(super) fn comment(&mut self) {
        if self.first {
            self.doc = false;
        }
    }

    /// Whether a string that comes now, alone, is a doc.
    pub(super) fn doc(&self) -> bool {
        self.doc && self.state == State::Start
    }

    /// A word at `depth`; whether the names are declared.
    pub(super) fn word(&mut self, range: TextRange, said: Said, depth: u32) -> bool {
        self.doc = false;
        self.function = None;
        // What ends a line decides its newline at any depth, as Go's semicolons are inserted.
        self.valued = true;
        if depth != self.depth {
            // F#'s `task { let! value = ... }`: a statement begins inside the brackets.
            if self.nested && said.head {
                self.restart(depth);
                self.keyword = true;
            }
            return false;
        }
        self.colon = false;
        // `width(s)::Int = 2`: a short function's return type, its name still to declare.
        if self.defined.is_some() {
            return false;
        }
        match self.state {
            // `for item in items`: one name, and not `for key, value in items`, nor the
            // comparison of `item in items`.
            State::Names { comma: false } if said.single && self.keyword => {
                let one = self.items == 1 && !self.chained;
                // The names are the declarer's to take.
                self.state = State::Off;
                return one;
            }
            // `} else if found := find(); found {`: a head begins the names again.
            _ if said.head => {
                self.keyword = true;
                self.state = State::Start;
                self.items = 0;
                self.chained = false;
            }
            // `greet person n`: every name, and no constructor, `go Nothing acc`.
            State::Names { comma: false } if self.curried && !said.reserved => {
                if !said.capitalized && !std::mem::take(&mut self.signed) {
                    self.names.push(range);
                }
            }
            State::Guarded => {}
            // `let rec go x = ...`: the names are still to come.
            State::Start if self.keyword && said.modifier => {}
            State::Start if said.reserved => {
                self.keyword = true;
                self.header |= said.documented;
                if self.items == 0 && self.opener.is_none() {
                    self.opener = said.opens;
                }
                self.off();
            }
            // `Just x = ...`, `Red`: a constructor's pattern, and no name.
            State::Start if self.curried && said.capitalized => self.off(),
            State::Start => {
                self.names.clear();
                self.names.push(range);
                self.items = 1;
                self.state = State::Names { comma: false };
            }
            State::Names { comma: true } if !said.reserved => {
                self.names.push(range);
                self.items += 1;
                self.state = State::Names { comma: false };
            }
            // `self.size`: a member, no name.
            State::Item { dot: true } => self.state = State::Item { dot: false },
            _ => self.off(),
        }
        false
    }

    /// A mark at `depth`, other than a `;`, `skip` when the rules read it past; whether the names
    /// are declared.
    pub(super) fn mark(&mut self, rules: &Statements, mark: &str, skip: bool, depth: u32) -> bool {
        self.doc = false;
        self.function = None;
        self.valued = matches!(mark, "++" | "--");
        if depth != self.depth {
            return false;
        }
        // `area(r) = ...` declares `area`, and `area(r)::Float64 = ...` as well.
        if let Some(name) = self.defined.take() {
            if assigns(rules, mark) {
                self.names.clear();
                self.names.push(name);
                self.state = State::Off;
                return true;
            }
            if mark == "::" {
                self.defined = Some(name);
                return false;
            }
        }
        if self.curried
            && let Some(declared) = self.curried_mark(rules, mark)
        {
            return declared;
        }
        let begins = rules.begin.iter().any(|begin| &**begin == mark);
        self.colon = self.header && begins;
        let ended = matches!(
            self.state,
            State::Names { comma: false } | State::Item { dot: false }
        );
        match self.state {
            // `value, = pair`.
            State::Names { comma: true } if assigns(rules, mark) => {
                self.state = State::Start;
                self.items = 0;
                self.chained = true;
                return true;
            }
            // `def run(base = settings, block = nil)`: after a `=`, a `,` lists values, and no
            // names, as `a, b = pair` does.
            _ if ended && mark == "," && self.chained => {
                self.off();
                return false;
            }
            _ if ended && mark == "," => {
                self.state = State::Names { comma: true };
                return false;
            }
            // `a = b = 0`, `self.size = size = 0`: the names after it may be assigned too.
            _ if ended && assigns(rules, mark) => {
                self.state = State::Start;
                self.items = 0;
                self.chained = true;
                return true;
            }
            State::Names { comma: false }
                if self.items == 1
                    && !self.chained
                    && rules.single.iter().any(|single| &**single == mark) =>
            {
                self.state = State::Off;
                self.begin(begins);
                return true;
            }
            // A label, `retry:`: the statement after it begins.
            State::Names { comma: false } if begins && self.items == 1 => {
                self.state = State::Start;
                self.items = 0;
                return false;
            }
            // `programs.git.enable = true`: each part of a path is a name, in Nix.
            State::Names { comma: false } if mark == "." && rules.paths => {
                self.state = State::Names { comma: true };
                return false;
            }
            // `self.size`, `rows[0].size`: the item is a member, and no name.
            State::Names { comma: false } | State::Item { dot: false } if mark == "." => {
                if matches!(self.state, State::Names { .. }) {
                    self.names.pop();
                }
                self.state = State::Item { dot: true };
                return false;
            }
            // `*rest, last = items`.
            State::Start | State::Names { comma: true } if skip => return false,
            _ => self.off(),
        }
        self.begin(begins);
        false
    }

    /// A mark in a curried statement: whether its names are declared, when it decides.
    fn curried_mark(&mut self, rules: &Statements, mark: &str) -> Option<bool> {
        let guard = rules.guards.iter().any(|guard| &**guard == mark);
        match self.state {
            // F#'s `let! value = ...`: the binding's `!`, after its keyword.
            State::Start if self.keyword && mark == "!" => Some(false),
            // The equation's body follows, which declares nothing but in a `let` or a `where`.
            State::Names { comma: false } | State::Guarded if assigns(rules, mark) => {
                // A method's name is somebody's: its parameters are declared, and it is not.
                if self.context.methods && !self.names.is_empty() {
                    self.names.remove(0);
                }
                self.state = State::Off;
                Some(true)
            }
            State::Names { comma: false } if guard => {
                self.state = State::Guarded;
                Some(false)
            }
            // `let a, b = pair`: a tuple's pattern, whose names are not declared.
            State::Names { comma: false } if mark == "," => {
                self.off();
                Some(false)
            }
            // `go (Just x) GT.AlignCenter`: a constructor's module, between parameters.
            State::Names { comma: false } if mark == "." => Some(false),
            // `go !acc ~rest`: a strict or a lazy pattern, which is no parameter's name.
            State::Names { comma: false } if matches!(mark, "!" | "~") => {
                self.signed = true;
                Some(false)
            }
            // `all@(first:_)`: an as-pattern's name, which is no parameter's.
            State::Names { comma: false } if mark == "@" => {
                self.names.pop();
                Some(false)
            }
            // A class's `area :: a -> Int`.
            State::Names { comma: false }
                if self.context.signatures
                    && self.names.len() == 1
                    && rules.sign.as_deref() == Some(mark) =>
            {
                self.state = State::Off;
                Some(true)
            }
            State::Guarded => Some(false),
            _ => None,
        }
    }

    /// A `begin` mark in a statement a keyword opened: another begins, `else: total = 0`.
    fn begin(&mut self, begins: bool) {
        if begins && self.keyword {
            self.state = State::Start;
            self.items = 0;
            self.chained = false;
        }
    }

    /// A bracket opened at `depth`: a block's begins its statements, and another holds none of
    /// this one's names.
    pub(super) fn open(&mut self, rules: &Statements, bracket: char, depth: u32) {
        self.doc = false;
        self.valued = false;
        if depth == self.depth {
            // `area(r) = ...`: a name alone, and its brackets, which an assign may follow.
            self.defined = match (self.state, self.names.last()) {
                (State::Names { comma: false }, Some(&name))
                    if rules.defines && bracket == '(' && self.items == 1 =>
                {
                    Some(name)
                }
                _ => None,
            };
        }
        // `greet() {`: a name alone, and a `(` after it.
        self.function = match (self.state, self.names.last()) {
            (State::Names { comma: false }, Some(&name))
                if rules.functions && bracket == '(' && depth == self.depth && self.items == 1 =>
            {
                Some(name)
            }
            _ => None,
        };
        if rules.blocks.contains(&bracket) {
            self.restart(depth + 1);
            return;
        }
        if depth != self.depth {
            return;
        }
        self.colon = false;
        match self.state {
            // `go (Just x) acc`: a pattern's brackets, between parameters.
            State::Names { comma: false } | State::Guarded if self.curried => self.signed = false,
            // `(!?) m k = ...`: an operator named in brackets, whose parameters follow; and a
            // pattern bound whole, `(a, b) = pair`, which names nothing.
            State::Start if self.curried && !self.keyword => {
                self.state = State::Names { comma: false };
            }
            // `emoji[key]=value`: a name indexed is still the one assigned, in a shell.
            State::Names { comma: false } if rules.indexed && bracket == '[' => {
                self.state = State::Item { dot: false };
            }
            // `rows[0]`, `(start, end)`: an item, and no name.
            State::Names { comma: false } => {
                self.names.pop();
                self.state = State::Item { dot: false };
            }
            State::Item { dot: false } => {}
            State::Start | State::Names { comma: true } if !self.keyword || self.chained => {
                self.items += 1;
                self.state = State::Item { dot: false };
            }
            _ => self.off(),
        }
    }

    /// A bracket closed, back at `depth`: an item's, or a block's, after which nothing the
    /// statement holds is declared; what it declares, a function's name, `greet()`.
    pub(super) fn close(&mut self, depth: u32) -> Option<TextRange> {
        self.doc = false;
        self.valued = true;
        let function = self.function.take().filter(|_| depth == self.depth);
        if depth > self.depth {
            return None;
        }

        self.colon = false;
        let pattern = self.curried
            && matches!(self.state, State::Names { comma: false } | State::Guarded)
            && depth == self.depth;
        if !pattern && (depth < self.depth || self.state != (State::Item { dot: false })) {
            self.depth = depth;
            self.off();
        }
        function
    }

    /// A literal at `depth`.
    pub(super) fn value(&mut self, depth: u32) {
        self.doc = false;
        self.function = None;
        self.valued = true;
        if depth == self.depth {
            self.colon = false;
            // `go 0 acc`: a literal's pattern, between parameters.
            if self.curried && matches!(self.state, State::Names { comma: false } | State::Guarded)
            {
                self.signed = false;
            } else {
                self.off();
            }
        }
    }

    /// The statement at `depth` ended; the next begins.
    pub(super) fn end(&mut self, depth: u32) {
        // A statement that held nothing, a line of comments, changes nothing.
        if depth != self.depth || (self.state == State::Start && !self.keyword && !self.chained) {
            return;
        }
        self.doc = self.header && self.colon;
        self.first = false;
        self.restart(depth);
    }

    /// A block of the layout closed, and the statement around it goes on, which nothing was read
    /// of: none of what follows is declared.
    pub(super) fn resume(&mut self) {
        self.off();
    }

    /// A block of the layout opened at `depth`: its statements begin, inside brackets as well,
    /// `(\x -> do let y = ...)`.
    pub(super) fn enter(&mut self, depth: u32) {
        self.restart(depth);
    }

    fn restart(&mut self, depth: u32) {
        self.depth = depth;
        self.state = State::Start;
        self.names.clear();
        self.defined = None;
        self.items = 0;
        self.keyword = false;
        self.chained = false;
        self.header = false;
        self.colon = false;
        self.valued = false;
        self.opener = None;
        self.signed = false;
    }

    fn off(&mut self) {
        self.state = State::Off;
        self.names.clear();
        self.defined = None;
    }

    pub(super) fn ranges_mut(&mut self) -> impl Iterator<Item = &mut TextRange> {
        (self.names.iter_mut())
            .chain(self.function.iter_mut())
            .chain(self.defined.iter_mut())
    }
}

/// Whether `mark` assigns: one of `assign`, or one with a value's sign written against it, which
/// the scanner reads as one mark, `path=.git`, `count=-1`; and not `==`, `=>` nor Ruby's `=~`.
fn assigns(rules: &Statements, mark: &str) -> bool {
    rules.assign.iter().any(|assign| {
        mark == &**assign
            || mark
                .strip_prefix(&**assign)
                .is_some_and(|rest| rest.starts_with(['.', '-', '+', '!', '/', '*', '@', '&', '%']))
    })
}
