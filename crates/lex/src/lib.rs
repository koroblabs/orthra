//! Where prose is in a file, found by a lexer from its language's rules, written as data: the
//! comments, the text of the strings, the names the file declares, and what it skips.
//!
//! The engine every host is read with. A spell checker needs no syntax tree,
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
/// HTML around PHP, a page's `<script>`. A language's rules are read on its first use, so the first
/// document pays for its own language and the ones its regions are, not for every language's
/// (2026-11-30: 7 to 16 ms for all 55 at once).
#[derive(Debug, Default)]
pub struct Languages {
    ids: Vec<&'static str>,
    texts: Vec<&'static str>,
    rules: Vec<std::sync::OnceLock<Result<Rules, String>>>,
}

impl Languages {
    /// The languages of `sources`, each its id and its `lex.toml`. A file that does not read is
    /// that language's error alone.
    pub fn new(sources: impl IntoIterator<Item = (&'static str, &'static str)>) -> Languages {
        let mut languages = Languages::default();
        for (id, text) in sources {
            languages.ids.push(id);
            languages.texts.push(text);
            languages.rules.push(std::sync::OnceLock::new());
        }
        languages
    }

    pub fn index(&self, id: &str) -> Option<usize> {
        self.ids.iter().position(|known| *known == id)
    }

    pub fn rules(&self, index: usize) -> Result<&Rules, &str> {
        let (Some(rules), Some(text)) = (self.rules.get(index), self.texts.get(index)) else {
            return Err("no such language");
        };
        match rules.get_or_init(|| Rules::parse(text)) {
            Ok(rules) => Ok(rules),
            Err(err) => Err(err),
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
