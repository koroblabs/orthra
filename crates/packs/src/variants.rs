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
    /// A bit for each spelling's [`sketch`]: a word whose bit is clear is none, and is not looked
    /// up. Most of a page's words are no spelling: looked up whole, they cost
    /// `inconsistent-spelling` 0.8 ms of a keystroke in phrost's 43 000-word `08-types.md`
    /// (2026-11-30).
    sketched: Box<[u64]>,
}

/// How many bits [`Index::sketched`] holds: some 2 600 spellings set about one in 25.
const SKETCH_BITS: u32 = 16;

/// A word's bit in [`Index::sketched`], from its length, its first byte and its last three: what
/// tells most words from a spelling without reading them whole. `word` has three bytes at least.
fn sketch(word: &str) -> usize {
    let bytes = word.as_bytes();
    let n = bytes.len();
    let ends = u32::from_le_bytes([bytes[0], bytes[n - 3], bytes[n - 2], bytes[n - 1]]);
    let mixed = ends.wrapping_mul(0x9E37_79B1) ^ (n as u32).wrapping_mul(0x85EB_CA6B);
    (mixed.wrapping_mul(0xC2B2_AE35) >> (32 - SKETCH_BITS)) as usize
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
        if word.len() >= 3 {
            let bit = sketch(word);
            if index.sketched[bit / 64] & 1 << (bit % 64) == 0 {
                return None;
            }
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
        // A word of fewer than three bytes has no sketch, and is looked up whole.
        let mut sketched = vec![0u64; 1 << (SKETCH_BITS - 6)].into_boxed_slice();
        for spelling in spellings.keys() {
            if spelling.len() >= 3 {
                let bit = sketch(spelling);
                sketched[bit / 64] |= 1 << (bit % 64);
            }
        }
        Index {
            spellings,
            shortest,
            sketched,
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
