//! Where prose is in a file, found by a lexer from its language's rules, written as data: the
//! comments, the text of the strings, the names the file declares, and what it skips.
//!
//! The second engine hosts are read with, beside tree-sitter. A spell checker needs no syntax tree,
//! only where a file's text is and which names it declares, and those are a lexer's to find: one
//! pass over the bytes, no grammar to load, nothing to keep between keystrokes but the text. A
//! language is its `lex.toml` ([`Rules`]), so adding one is a file and not code.

pub mod rules;

mod declare;
mod scan;

#[cfg(test)]
mod tests;

use orthra_text::TextRange;

pub use rules::Rules;
pub use scan::Lexed;

/// What a range of a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Text a markup language holds between its tags.
    Prose,
    Comment,
    Doc,
    /// The text of a string, between its quotes, escapes and interpolations.
    String,
    /// A string that is a value, held only to known typos: a path, a command.
    Value,
    /// A name being declared.
    Declaration,
    /// Claimed for nothing: what a `cfg` names, a path a `require` reads.
    Skip,
    /// Test code, whose strings are data.
    Test,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub range: TextRange,
    pub kind: Kind,
    /// The language whose rules found it, by its place in [`Languages`]: a page's script is
    /// JavaScript's, and its doc comments are read as JavaScript's.
    pub language: u16,
}

/// Everything `rules` find in `text`, added to `out` in no particular order: one language, and no
/// region of another.
pub fn scan(text: &str, rules: &Rules, out: &mut Vec<Token>) {
    scan::Scanner::new(text, rules, None, 0, out).run();
}

/// Every language the lexer reads, so that a region of one can be read by another's rules: the
/// HTML around PHP, a page's `<script>`.
#[derive(Debug, Default)]
pub struct Languages {
    ids: Vec<Box<str>>,
    rules: Vec<Result<Rules, String>>,
}

impl Languages {
    /// The languages of `sources`, each its id and its `lex.toml`. A file that does not read is
    /// that language's error alone.
    pub fn new<'a>(sources: impl IntoIterator<Item = (&'a str, &'a str)>) -> Languages {
        let mut languages = Languages::default();
        for (id, text) in sources {
            languages.ids.push(id.into());
            languages.rules.push(Rules::parse(text));
        }
        languages
    }

    pub fn index(&self, id: &str) -> Option<usize> {
        self.ids.iter().position(|known| &**known == id)
    }

    pub fn rules(&self, index: usize) -> Result<&Rules, &str> {
        match self.rules.get(index) {
            Some(Ok(rules)) => Ok(rules),
            Some(Err(err)) => Err(err),
            None => Err("no such language"),
        }
    }

    /// Everything the language at `index` finds in `text`, and every language its regions are.
    pub fn scan(&self, text: &str, index: usize, out: &mut Vec<Token>) {
        if let Ok(rules) = self.rules(index) {
            let language = u16::try_from(index).unwrap_or(u16::MAX);
            scan::Scanner::new(text, rules, Some(self), language, out).run();
        }
    }
}
