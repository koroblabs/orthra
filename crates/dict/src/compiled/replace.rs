//! `REP`: the misspellings a dictionary's authors expect, as text to replace and what replaces it.
//!
//! Hunspell tries these first, for "the typical spelling mistakes when the incorrect form differs
//! by more than 1 letter from the right form" (its manual): `f` for `ph`, `shun` for `tion`, and in
//! Polish `en` for `ę` and `ż` for `rz`. `bendzie` is two edits from `będzie` and one from
//! `bandzie`, and a search by edits alone offered `bandzie` and never `będzie`. A form a row makes
//! is offered as if one edit away, and before the others as near, as Hunspell offers it first:
//! `fone` gets `phone` before `fine`, which is written far more often.
//!
//! A row replaces one place at a time. `^` anchors its text at the start of the word, `$` at the
//! end, and `_` in what replaces it is a space: `alot` is `a lot`, each word checked on its own.

use super::{CompiledDict, title};
use crate::Dictionary;

#[cfg(test)]
mod tests;

/// One row of `REP`.
#[derive(Debug)]
pub(crate) struct Replacement {
    from: String,
    to: String,
    /// `^`: only at the start of the word.
    start: bool,
    /// `$`: only at its end.
    end: bool,
}

impl Replacement {
    /// The row `REP <from> <to>`, from its two sides as written.
    pub(crate) fn new(from: &str, to: &str) -> Replacement {
        let (start, from) = match from.strip_prefix('^') {
            Some(rest) => (true, rest),
            None => (false, from),
        };
        let (end, from) = match from.strip_suffix('$') {
            Some(rest) => (true, rest),
            None => (false, from),
        };
        Replacement {
            from: from.replace('_', " "),
            to: to.replace('_', " "),
            start,
            end,
        }
    }
}

impl CompiledDict {
    /// The words `REP`'s rows make of `word`, a word in lower case, one place replaced at a time:
    /// each as the dictionary holds it, capitalized for a name.
    pub(super) fn replaced(&self, word: &str, out: &mut Vec<String>) {
        for row in &self.replacements {
            if row.from.is_empty() {
                continue;
            }
            for (at, _) in word.match_indices(row.from.as_str()) {
                let after = at + row.from.len();
                if (row.start && at != 0) || (row.end && after != word.len()) {
                    continue;
                }
                let form = format!("{}{}{}", &word[..at], row.to, &word[after..]);
                if form.contains(' ') {
                    if form
                        .split(' ')
                        .all(|part| !part.is_empty() && self.check(part))
                    {
                        out.push(form);
                    }
                } else if self.has(&form) {
                    out.push(form);
                } else {
                    let name = title(&form);
                    if self.has(&name) {
                        out.push(name);
                    }
                }
            }
        }
    }
}
