//! A statement's first names, declared by the mark after them: Python's `a, b = 1, 2` and
//! `count: int`, Go's `value, err := parse(text)`. Where a statement ends, at a `;` or at a newline
//! the rules say ends one, and where one begins: there, after a keyword of `heads`, inside a block's
//! bracket, after a `begin` mark in a statement a keyword opened. And whether a string that comes
//! now is a doc: the first statement of a file, or of a block that a statement opened by one of
//! `docs` holds, `def area(self):` and then its string.

use orthra_text::TextRange;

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
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    /// Its first word is still to come.
    Start,
    /// Items, the last a name, and whether a `,` came after it.
    Names { comma: bool },
    /// Items, the last no name, `self.size` or `rows[0]`, and whether a `.` came last.
    Item { dot: bool },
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
            return false;
        }
        self.colon = false;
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
            State::Start if said.reserved => {
                self.keyword = true;
                self.header |= said.documented;
                self.off();
            }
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
        if depth < self.depth || self.state != (State::Item { dot: false }) {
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
            self.off();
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

    fn restart(&mut self, depth: u32) {
        self.depth = depth;
        self.state = State::Start;
        self.names.clear();
        self.items = 0;
        self.keyword = false;
        self.chained = false;
        self.header = false;
        self.colon = false;
        self.valued = false;
    }

    fn off(&mut self) {
        self.state = State::Off;
        self.names.clear();
    }

    pub(super) fn ranges_mut(&mut self) -> impl Iterator<Item = &mut TextRange> {
        self.names.iter_mut().chain(self.function.iter_mut())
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
