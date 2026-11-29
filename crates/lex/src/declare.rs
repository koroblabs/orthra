//! Which names a file declares, from the words and marks of its code as the scanner reads them,
//! by its language's `[declare]` rules: the name after a keyword, the names a scope's brackets
//! hold, the names of a list up to its `;`, and a variable assigned to.

use orthra_text::TextRange;
use rustc_hash::FxHashMap;

use crate::{
    Kind, Token,
    rules::{Declare, Mark, Word},
};

pub(crate) struct Declarer<'a> {
    rules: &'a Declare,
    /// What each word the rules name is to them.
    words: &'a FxHashMap<Box<str>, Word>,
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

struct Waiting {
    scope: usize,
    depth: u32,
    angle: i32,
}

/// A scope's brackets or a list, and where its marks have got to.
struct Frame {
    mark: Mark,
    /// The depth of the names it marks.
    depth: u32,
    /// For [`Mark::First`]: a new item has begun.
    first: bool,
    /// For [`Mark::After`]: its word has been read.
    after: bool,
    /// A closure's parameters, closed by the next `|` at its depth.
    closure: bool,
    /// The depth outside the scope's own bracket: it ends when the code is back there.
    base: u32,
}

#[derive(Clone, Copy)]
enum Last {
    Nothing,
    Word {
        range: TextRange,
        variable: bool,
        depth: u32,
        reserved: bool,
        /// After `::` or `->`: a member, `self::$cache`, and not a name of its own.
        accessed: bool,
    },
    Mark {
        access: bool,
    },
    Open,
    /// A closing bracket, or a literal: what a value ends with.
    Value,
}

impl<'a> Declarer<'a> {
    pub(crate) fn new(
        rules: &'a Declare,
        words: &'a FxHashMap<Box<str>, Word>,
        language: u16,
    ) -> Declarer<'a> {
        Declarer {
            rules,
            words,
            language,
            pending: Pending::None,
            held: None,
            pattern: false,
            path: None,
            waiting: Vec::new(),
            frames: Vec::new(),
            lists: Vec::new(),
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

    pub(crate) fn word(
        &mut self,
        range: TextRange,
        word: &str,
        variable: bool,
        depth: u32,
        out: &mut Vec<Token>,
    ) {
        if let Some(held) = self.held.take() {
            self.declare(held, out);
        }
        // One lookup a word: most words are no keyword of any rule.
        let known = if variable { None } else { self.words.get(word) };
        let reserved = known.is_some_and(|known| known.reserved);
        let skip = known.is_some_and(|known| known.skip);
        // A keyword after `::` or `->` is a name: `Foo::class`.
        let accessed = matches!(self.last, Last::Mark { access: true });
        self.last = Last::Word {
            range,
            variable,
            depth,
            reserved,
            accessed,
        };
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
        for frame in self
            .frames
            .iter_mut()
            .chain(self.lists.iter_mut())
            .filter(|frame| frame.depth == depth)
        {
            match &frame.mark {
                Mark::Variables if variable => declared = true,
                Mark::First if frame.first => {
                    // `|mut total|`: read past to the name.
                    if skip {
                        continue;
                    }
                    frame.first = false;
                    if !variable && !reserved {
                        declared = true;
                        // `|PackError(why)|` is a pattern's, `|name|` a name.
                        pattern |= frame.closure;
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
        if variable || accessed {
            return;
        }
        let Some(known) = known else {
            return;
        };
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
        for &scope in &known.scopes {
            self.waiting.push(Waiting {
                scope,
                depth,
                angle: 0,
            });
        }
        for &index in &known.lists {
            let list = &self.rules.lists[index];
            {
                self.lists.push(Frame {
                    mark: list.mark.clone(),
                    depth,
                    first: true,
                    after: false,
                    closure: false,
                    base: depth,
                });
            }
        }
    }

    pub(crate) fn mark(&mut self, mark: &str, depth: u32, out: &mut Vec<Token>) {
        if let Some(held) = self.held.take()
            && !(mark.starts_with("::") || mark.starts_with('!'))
        {
            self.declare(held, out);
        }
        let last = self.last;
        self.last = Last::Mark {
            access: matches!(mark, "::" | "->" | "?->" | "."),
        };
        match self.pending {
            Pending::Bang if mark.starts_with('!') => self.pending = Pending::Name,
            // `function &name()`: a reference, and still the name to come.
            Pending::Name if mark == "&" => {}
            _ => self.pending = Pending::None,
        }
        if self.path == Some(depth) && matches!(mark, "\\" | "::") {
            return;
        }
        self.path = None;
        let named = mark.starts_with(':') && !mark.starts_with("::");
        let assigned = mark.starts_with('=') && !mark[1..].starts_with(['=', '>']);
        if let Last::Word {
            range,
            variable,
            depth: at,
            reserved,
            accessed,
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
        for frame in self.frames.iter_mut().filter(|frame| frame.depth == depth) {
            if mark == "," {
                frame.first = true;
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
                self.frames.push(Frame {
                    mark: Mark::First,
                    depth,
                    first: true,
                    after: false,
                    closure: true,
                    base: depth,
                });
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

    pub(crate) fn open(&mut self, bracket: char, depth: u32, out: &mut Vec<Token>) {
        if let Some(held) = self.held.take()
            && bracket == '['
        {
            self.declare(held, out);
        }
        self.last = Last::Open;
        self.pending = Pending::None;
        self.path = None;
        let rules = self.rules;
        let mut entered = Vec::new();
        self.waiting.retain(|waiting| {
            if waiting.depth != depth {
                return true;
            }
            let scope = &rules.scopes[waiting.scope];
            if bracket == scope.open && waiting.angle <= 0 {
                entered.push(Frame {
                    mark: scope.mark.clone(),
                    depth: depth + scope.depth,
                    first: true,
                    after: false,
                    closure: false,
                    base: depth,
                });
                return false;
            }
            // A body opened before the bracket the scope waits for: `fn` with no `(` is no
            // function.
            !(bracket == '{' && scope.open != '{')
        });
        self.frames.extend(entered);
    }

    /// A literal: a number, a string, a character. What follows it is not a closure's `|`.
    pub(crate) fn value(&mut self, out: &mut Vec<Token>) {
        if let Some(held) = self.held.take() {
            self.declare(held, out);
        }
        self.pending = Pending::None;
        self.last = Last::Value;
    }

    pub(crate) fn close(&mut self, depth: u32, out: &mut Vec<Token>) {
        if let Some(held) = self.held.take() {
            self.declare(held, out);
        }
        self.last = Last::Value;
        self.pending = Pending::None;
        self.path = None;
        self.frames
            .retain(|frame| frame.base < depth || (frame.closure && frame.depth <= depth));
        self.lists.retain(|list| list.depth <= depth);
        self.waiting.retain(|waiting| waiting.depth <= depth);
    }

    /// The end of the code: a pattern's name still held is declared.
    pub(crate) fn finish(&mut self, out: &mut Vec<Token>) {
        if let Some(held) = self.held.take() {
            self.declare(held, out);
        }
    }
}
