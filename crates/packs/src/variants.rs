//! `variants`: the words a pack writes its own way where another pack writes them another, neither
//! writing the other's: en-GB's `colour` for en-US's `color`, `centre` for `center`
//! (`packs/en-GB/variants.tsv`, from VarCon). What `inconsistent-spelling` reads.
//!
//! A row per word, tab-separated: the other pack's spelling, then this pack's. The rows are read
//! where they are embedded, and indexed by both spellings on the first word asked about, so the
//! variants of a pack no check asks about cost nothing but their check when the pack is read.

use std::sync::OnceLock;

use rustc_hash::FxHashMap;

#[cfg(test)]
mod tests;

/// A pack's spellings of the words another pack writes another way.
#[derive(Debug)]
pub struct Variants {
    /// The tag of the pack whose spellings the first column holds: `en-US`.
    of: Box<str>,
    text: &'static str,
    index: OnceLock<Index>,
}

#[derive(Debug)]
struct Index {
    spellings: FxHashMap<&'static str, Spelling>,
    /// The fewest bytes a spelling has: a shorter word is no spelling, and is not looked up.
    shortest: usize,
}

/// Which pack's way a word is written, and the other pack's way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spelling {
    /// This pack's: `colour`, and `color` is the other's.
    Ours { theirs: &'static str },
    /// The other pack's: `color`, and `colour` is this one's.
    Theirs { ours: &'static str },
}

impl Variants {
    /// The variants `text` lists against the pack `of`: two words a row, tab-separated, and `#`
    /// starting a comment line. A row of another shape is refused, with its line.
    pub(crate) fn new(of: &str, text: &'static str) -> Result<Variants, String> {
        for (at, row) in Variants::rows_of(text) {
            if Variants::split(row).is_none() {
                return Err(format!(
                    "line {}: not two words with a tab between: {row:?}",
                    at + 1
                ));
            }
        }
        Ok(Variants {
            of: of.into(),
            text,
            index: OnceLock::new(),
        })
    }

    /// The tag of the pack whose spellings these are the other way of.
    pub fn of(&self) -> &str {
        &self.of
    }

    /// Which pack's way `word` is written, in lower case as the rows are; `None` for a word both
    /// write alike, or that neither writes.
    pub fn spelling(&self, word: &str) -> Option<Spelling> {
        let index = self.index.get_or_init(|| self.indexed());
        if word.len() < index.shortest {
            return None;
        }
        index.spellings.get(word).copied()
    }

    fn indexed(&self) -> Index {
        let mut spellings = FxHashMap::default();
        let mut shortest = usize::MAX;
        for (_, row) in Variants::rows_of(self.text) {
            let Some((theirs, ours)) = Variants::split(row) else {
                continue;
            };
            spellings.insert(theirs, Spelling::Theirs { ours });
            spellings.insert(ours, Spelling::Ours { theirs });
            shortest = shortest.min(theirs.len()).min(ours.len());
        }
        Index {
            spellings,
            shortest,
        }
    }

    fn rows_of(text: &'static str) -> impl Iterator<Item = (usize, &'static str)> {
        text.lines()
            .enumerate()
            .filter(|(_, row)| !row.is_empty() && !row.starts_with('#'))
    }

    fn split(row: &str) -> Option<(&str, &str)> {
        let (theirs, ours) = row.split_once('\t')?;
        (!theirs.is_empty() && !ours.is_empty() && !ours.contains('\t') && theirs != ours)
            .then_some((theirs, ours))
    }
}
