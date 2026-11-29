//! A pack's `rare-words`: lists of words that are accepted and never offered, each a [`WordSet`],
//! compiled when orthra is for a built-in pack and read where it is embedded, in place of the
//! list's text. No index and no heap. Halving the text a line at a time had cost a lookup 2.5 µs
//! or more in en-US's 91 000 words, against a few tenths in the set (2026-11-29); an offset per
//! entry, before that, about 2 MB of RSS (2026-11-08).
//!
//! Case is read as the vocabulary reads it: see [`crate::vocabulary`].

use orthra_dict::{DictError, compiled::Bytes, word_set::WordSet};

#[cfg(test)]
mod tests;

#[derive(Debug)]
pub(crate) struct WordList {
    set: WordSet,
}

impl WordList {
    /// The list in `text`, one entry per line, `#` lines being comments: compiled now.
    pub(crate) fn new(text: &'static str) -> Result<WordList, DictError> {
        let compiled = WordSet::compile(
            text.lines()
                .map(str::trim_end)
                .filter(|line| !line.is_empty() && !line.starts_with('#')),
        )?;
        WordList::compiled(Bytes::Owned(compiled))
    }

    /// The list a build compiled.
    pub(crate) fn compiled(bytes: Bytes) -> Result<WordList, DictError> {
        Ok(WordList {
            set: WordSet::new(bytes)?,
        })
    }

    /// Whether `word` is in the list: in any case, or in capitals for an entry in capitals.
    pub(crate) fn accepts(&self, word: &str) -> bool {
        self.set.accepts(word)
    }
}
