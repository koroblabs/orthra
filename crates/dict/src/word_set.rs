//! A list of words as an FST, read where it lies: a pack's vocabulary and its rare words.
//!
//! Each word is keyed in lower case, with whether its entry is written in capitals, which only a
//! word in capitals matches: `INOUT` is SQL, and `inout` in prose is `input` mistyped. Halving a
//! list's text instead, a line at a time, cost 2.5 µs a word for en-US's vocabulary, seven times
//! a lookup in its compiled dictionary, and a rare word's check asked it for each prefix and
//! ending it tried (2026-11-29).

use std::{borrow::Cow, fmt};

use fst::Map;

use crate::{DictError, compiled::Bytes};

#[cfg(test)]
mod tests;

/// The FST type a word set is written with, so that no other table reads as one.
const FORMAT: u64 = 0x574f_5244;

/// An entry's value: written in capitals.
const CAPITALS: u64 = 1;

pub struct WordSet {
    map: Map<Bytes>,
}

impl WordSet {
    /// The set of `entries`, one spelling of each word.
    pub fn compile<'a>(entries: impl IntoIterator<Item = &'a str>) -> Result<Vec<u8>, DictError> {
        let mut keys: Vec<(String, u64)> = entries
            .into_iter()
            .map(|entry| {
                (
                    entry.to_lowercase(),
                    if capitals(entry) { CAPITALS } else { 0 },
                )
            })
            .collect();
        // Sorted by key, an entry not in capitals first, which the dedup keeps: it matches every
        // spelling the one in capitals does.
        keys.sort_unstable();
        keys.dedup_by(|later, earlier| later.0 == earlier.0);
        let failed = |err: fst::Error| DictError(format!("the words do not compile: {err}"));
        let mut builder = fst::raw::Builder::new_type(Vec::new(), FORMAT).map_err(failed)?;
        for (key, value) in keys {
            builder.insert(key, value).map_err(failed)?;
        }
        builder.into_inner().map_err(failed)
    }

    /// The set [`WordSet::compile`] wrote.
    pub fn new(bytes: Bytes) -> Result<WordSet, DictError> {
        let fst = fst::raw::Fst::new(bytes)
            .map_err(|err| DictError(format!("a word list that does not read: {err}")))?;
        if fst.fst_type() != FORMAT {
            return Err(DictError(format!(
                "a word list of format {}, and this orthra reads {FORMAT}",
                fst.fst_type()
            )));
        }
        Ok(WordSet {
            map: Map::from(fst),
        })
    }

    /// Whether `word` is in the set: in any case, or in capitals for an entry in capitals.
    pub fn accepts(&self, word: &str) -> bool {
        let lower: Cow<'_, str> = if word.chars().any(char::is_uppercase) {
            word.to_lowercase().into()
        } else {
            word.into()
        };
        self.map
            .get(lower.as_bytes())
            .is_some_and(|value| value & CAPITALS == 0 || !word.chars().any(char::is_lowercase))
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

impl fmt::Debug for WordSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WordSet")
            .field("words", &self.map.len())
            .finish()
    }
}

/// Whether `entry` is written in capitals: two letters or more, none of them lower case.
pub fn capitals(entry: &str) -> bool {
    entry.chars().filter(|c| c.is_alphabetic()).count() > 1
        && !entry.chars().any(char::is_lowercase)
}
