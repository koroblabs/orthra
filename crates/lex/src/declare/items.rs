//! Names written before their type, item by item: Go's parameters, `(a, b int)`, declared when one
//! of the items has a type after its name and none when no item names one, `(int, error)`; a
//! struct's fields, `A, B int`, declared by the type after them, and not an embedded `io.Reader`;
//! an interface's methods, `Read(p []byte) (n int, err error)`, whose brackets hold names; and the
//! names each line of a group opens with, `const ( A = iota; B )`.

use orthra_text::TextRange;

use crate::{Kind, Token, rules::Mark};

use super::{Declarer, Frame, Last, Tentative};

impl Declarer<'_> {
    /// A word at `depth`, to the frames of names before their types.
    pub(super) fn item_word(
        &mut self,
        range: TextRange,
        reserved: bool,
        variable: bool,
        depth: u32,
        out: &mut Vec<Token>,
    ) {
        let language = self.language;
        for frame in self
            .frames
            .iter_mut()
            .chain(self.lists.iter_mut())
            .filter(|frame| frame.depth == depth)
        {
            match frame.mark {
                // `local -a cur prev`: each word, but an option's after its `-`.
                Mark::Words => {
                    if frame.first && !reserved && !variable {
                        declared(out, range, language);
                    }
                    frame.first = true;
                }
                Mark::Lines if frame.first => {
                    frame.first = false;
                    if !reserved {
                        declared(out, range, language);
                    }
                }
                Mark::Names | Mark::Fields => {
                    let fields = matches!(frame.mark, Mark::Fields);
                    let tentative = frame.tentative.get_or_insert_with(Tentative::empty);
                    if frame.first {
                        frame.first = false;
                        // A keyword opens an item with no name: `(int, error)`.
                        if !reserved {
                            tentative.names.push(range);
                            tentative.named_last = true;
                        }
                    } else if std::mem::take(&mut tentative.named_last) {
                        typed(tentative, fields, out, language);
                    }
                }
                _ => {}
            }
        }
        // `\case Just x -> ...`: a keyword ends a list of words, none after it a name of it.
        if reserved {
            self.lists
                .retain(|list| list.depth != depth || !matches!(list.mark, Mark::Words));
        }
    }

    /// A mark at `depth`: `io.Reader` is a type's path, `*Node` and `...string` a type.
    pub(super) fn item_mark(&mut self, mark: &str, depth: u32, out: &mut Vec<Token>) {
        let language = self.language;
        for list in self.lists.iter_mut().filter(|list| list.depth == depth) {
            if matches!(list.mark, Mark::Words) {
                list.first = false;
            }
        }
        for frame in self.frames.iter_mut().filter(|frame| frame.depth == depth) {
            if !matches!(frame.mark, Mark::Names | Mark::Fields | Mark::Lines) {
                continue;
            }
            let fields = matches!(frame.mark, Mark::Fields);
            if matches!(frame.mark, Mark::Lines) && mark == "=" {
                frame.after = true;
            }
            if mark == ";" {
                // A line's end: what it opened with had no type, `Embedded`.
                frame.first = true;
                frame.method = false;
                frame.after = false;
                if let Some(tentative) = &mut frame.tentative
                    && !matches!(frame.mark, Mark::Names)
                {
                    tentative.names.clear();
                    tentative.named_last = false;
                }
                continue;
            }
            let Some(tentative) = &mut frame.tentative else {
                continue;
            };
            if !std::mem::take(&mut tentative.named_last) {
                continue;
            }
            if mark == "." {
                tentative.names.pop();
            } else if mark.starts_with('*') || mark == "..." || mark == "<-" {
                typed(tentative, fields, out, language);
            }
        }
    }

    /// A bracket opened at `depth`: a type's, `[]byte`, `map[K]V`, or a method's parameters.
    pub(super) fn item_open(&mut self, bracket: char, depth: u32, out: &mut Vec<Token>) {
        let language = self.language;
        for list in self.lists.iter_mut().filter(|list| list.depth == depth) {
            if matches!(list.mark, Mark::Words) {
                list.first = false;
            }
        }
        let mut parameters = false;
        for frame in self.frames.iter_mut().filter(|frame| frame.depth == depth) {
            if !matches!(frame.mark, Mark::Names | Mark::Fields) {
                continue;
            }
            let fields = matches!(frame.mark, Mark::Fields);
            let tentative = frame.tentative.get_or_insert_with(Tentative::empty);
            let named = std::mem::take(&mut tentative.named_last);
            if fields && bracket == '(' {
                // `Read(p []byte) (n int, err error)`: a method, and its brackets' names.
                if named && tentative.names.len() == 1 {
                    for &name in &tentative.names {
                        declared(out, name, language);
                    }
                    tentative.names.clear();
                    frame.method = true;
                }
                parameters |= frame.method;
            } else if named {
                typed(tentative, fields, out, language);
            }
        }
        if parameters {
            let mut frame = Frame::new(Mark::Names, depth + 1, depth);
            frame.tentative = Some(Tentative::empty());
            self.frames.push(frame);
        }
    }

    /// The bracket at `depth` closes: parameters with a type are declared, `(a, b int)`.
    pub(super) fn item_close(&mut self, depth: u32, out: &mut Vec<Token>) {
        let language = self.language;
        // `local arr=(a b) other`: what follows the brackets is a word again.
        for list in self.lists.iter_mut().filter(|list| list.depth == depth) {
            if matches!(list.mark, Mark::Words) {
                list.first = true;
            }
        }
        for frame in self.frames.iter_mut().filter(|frame| frame.base == depth) {
            if matches!(frame.mark, Mark::Names)
                && let Some(tentative) = frame.tentative.take()
                && tentative.typed
            {
                for name in tentative.names {
                    declared(out, name, language);
                }
            }
        }
    }

    /// A value at `depth`: no type follows a name.
    pub(super) fn item_value(&mut self, depth: u32) {
        for list in self.lists.iter_mut().filter(|list| list.depth == depth) {
            if matches!(list.mark, Mark::Words) {
                list.first = true;
            }
        }
        for frame in self.frames.iter_mut().filter(|frame| frame.depth == depth) {
            if let Some(tentative) = &mut frame.tentative
                && matches!(frame.mark, Mark::Names | Mark::Fields)
            {
                tentative.named_last = false;
            }
        }
    }

    /// Whether a string at `depth` is a tag a scope skips.
    pub(crate) fn skips_strings(&self, depth: u32) -> bool {
        self.frames
            .iter()
            .chain(&self.lists)
            .any(|frame| frame.strings && frame.depth == depth)
    }

    /// A string skipped, which names nothing and still ends what a line holds:
    /// `autoload :Name, "path"`, and the next line is no part of it.
    pub(crate) fn skipped_string(&mut self) {
        self.last = Last::Value;
    }
}

/// A type follows the names: a field's are declared now, `A, B int`; parameters' when their
/// brackets close, all or none.
fn typed(tentative: &mut Tentative, fields: bool, out: &mut Vec<Token>, language: u16) {
    tentative.typed = true;
    if fields {
        for &name in &tentative.names {
            declared(out, name, language);
        }
        tentative.names.clear();
    }
}

/// `range` declared, once: a name two rules declare, a parameter's that a statement in its
/// brackets assigns too, `def run(base = nil)`, is one declaration.
pub(super) fn declared(out: &mut Vec<Token>, range: TextRange, language: u16) {
    let again = out
        .iter()
        .rev()
        .take(4)
        .any(|token| token.range == range && token.kind == Kind::Declaration);
    if !again {
        out.push(Token {
            range,
            kind: Kind::Declaration,
            language,
        });
    }
}
