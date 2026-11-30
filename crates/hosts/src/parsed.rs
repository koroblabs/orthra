//! What a host keeps of a document between two checks of it, so that a keystroke is read again
//! where it changed and not from the start.
//!
//! A lexical host keeps the lexer's scan (`orthra_lex::Lexed`), told of every edit to the text, in
//! order, before the next check, which reads it again only around them; the Markdown host keeps
//! its parse's blocks (`markdown.rs`). A host that reads whole every time keeps nothing here.

use std::fmt;

use orthra_text::TextRange;

#[derive(Default)]
pub struct Parsed {
    /// The lexer's last scan of the document, and the host that made it.
    pub(crate) lexed: Option<(&'static str, orthra_lex::Lexed<'static>)>,
    /// The Markdown host's last parse: see `markdown.rs`.
    pub(crate) markdown: Option<crate::markdown::Kept>,
}

impl Parsed {
    /// `range` of the text as it is now is about to become `inserted`.
    pub fn edit(&mut self, _before: &str, range: TextRange, inserted: &str) {
        if let Some((_, lexed)) = &mut self.lexed {
            lexed.edit(range, inserted.len());
        }
        if let Some(markdown) = &mut self.markdown {
            markdown.edit(range, inserted.len());
        }
    }

    /// The text is about to be replaced whole: nothing kept is worth keeping.
    pub fn clear(&mut self) {
        self.lexed = None;
        self.markdown = None;
    }
}

impl fmt::Debug for Parsed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Parsed")
            .field("lexed", &self.lexed.as_ref().map(|(host, _)| *host))
            .finish_non_exhaustive()
    }
}
