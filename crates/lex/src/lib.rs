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

/// What a range of a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Comment,
    Doc,
    /// The text of a string, between its quotes, escapes and interpolations.
    String,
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
}

/// Everything `rules` find in `text`, added to `out` in no particular order.
pub fn scan(text: &str, rules: &Rules, out: &mut Vec<Token>) {
    scan::Scanner::new(text, rules, out).run();
}
