//! A word written as two run together, offered as the two: `noone` is `no one`, `everytime` is
//! `every time`, `wogóle` is Polish's `w ogóle`. The space is one edit, so such a pair is as near as
//! any word one edit away, and is offered after those, as Hunspell offers it: `befor` gets
//! `before` and only then `be for`.
//!
//! A pack asks for it with `two-words = { ranks = N }`, and each part must be a word of its own
//! dictionary among its `N` most written ranks. Any word of the dictionary would do too much:
//! English's has `pr`, `ck` and every letter, and offered `pr editors` for `preditors` and `pat ck`
//! for `patck` (2026-11-29).

use orthra_dict::{Candidate, ranks::Ranks};

use super::Pack;

impl Pack {
    /// `word` cut in two at each place where both parts are among the words the pack writes most,
    /// added to `out` unless a candidate already there is the same.
    pub(super) fn two_words(&self, word: &str, ranks: Option<&Ranks>, out: &mut Vec<Candidate>) {
        let (Some(most), Some(ranks)) = (self.two_words, ranks) else {
            return;
        };
        let dictionary = &self.dictionaries.get().main;
        let part =
            |part: &str| ranks.rank(part).is_some_and(|rank| rank < most) && dictionary.check(part);
        for (at, _) in word.char_indices().skip(1) {
            let (left, right) = word.split_at(at);
            if !part(left) || !part(right) {
                continue;
            }
            let pair = format!("{left} {right}");
            if !out
                .iter()
                .any(|known| known.word.to_lowercase() == pair.to_lowercase())
            {
                out.push(Candidate {
                    word: pair,
                    edits: 1,
                    expected: false,
                });
            }
        }
    }

    /// How often a pair is written, as its rarer word: `as well` before `ass well`.
    pub(super) fn pair_rank(pair: &str, ranks: &Ranks) -> Option<u32> {
        let (left, right) = pair.split_once(' ')?;
        Some(ranks.rank(left)?.max(ranks.rank(right)?))
    }
}
