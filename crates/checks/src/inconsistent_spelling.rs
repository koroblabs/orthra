//! `inconsistent-spelling`: a file that writes some words one variety's way and others the other
//! variety's, `colour` beside `center`, with both varieties' packs on. Each word is right in one of
//! them, so neither pack says anything, and the file reads as written by two people.
//!
//! Which words are written which way is data: a pack's `variants`, en-GB's against en-US's, of
//! words each writes only its own way (`orthra_packs::variants`). When one way clearly wins, the
//! words written the other are told, with the winning way as their fix ([`AT_LEAST`],
//! [`TIMES`]). A file written one way, whichever, says nothing, and so does one written both ways
//! about as often: there is no telling which was meant.
//!
//! Only prose counts: a word in lower case, accepted by the packs and not by a list, and not joined
//! to another by a hyphen. Code, names and headings are left out, since an API's `color`, a
//! `Center for ...` or `rust-analyzer` is not the writer's choice; so is a word a words file or an
//! `orthra: ignore` lists, which is how a writer says a spelling is meant.

use orthra_lexicon::Verdict;
use orthra_packs::variants::Spelling;
use orthra_segment::Shape;
use orthra_text::script::Script;

use crate::{Check, CheckCode, DocFacts, Finding};

#[cfg(test)]
mod tests;

#[derive(Debug)]
pub struct InconsistentSpelling;

/// The fewest words one way, and how many times the other way's, for a file to be written that
/// way. On the zero corpus with both Englishes on, telling the fewer whatever the counts was 27
/// findings, among them a file of the LSP's American text with three words one way and two the
/// other, and phrost's `CLAUDE.md`, seven and nine; held to these, it was 12, each one word in a
/// file written the other way throughout: `colour` once in a Helix theme that writes `color` nine
/// times (2026-11-29).
const AT_LEAST: usize = 3;
const TIMES: usize = 3;

impl InconsistentSpelling {
    /// Whether `more` words one way is clearly more than `fewer` the other.
    fn clearly_more(more: usize, fewer: usize) -> bool {
        fewer > 0 && more >= AT_LEAST && more >= TIMES * fewer
    }
}

impl Check for InconsistentSpelling {
    fn code(&self) -> CheckCode {
        CheckCode("inconsistent-spelling")
    }

    fn run(&self, facts: &DocFacts<'_>, out: &mut Vec<Finding>) {
        for ours in facts.packs.iter() {
            let Some(variants) = ours.variants() else {
                continue;
            };
            let Some(theirs) = facts.packs.iter().find(|pack| pack.tag() == variants.of()) else {
                continue;
            };
            // Each word written either way, by its index, with the other way of writing it.
            let (mut our_way, mut their_way) = (Vec::new(), Vec::new());
            // Every word is asked, in a file's prose most of them: what is cheapest to ask, and
            // what tells most words from a spelling, comes first.
            let facts_of = facts
                .words
                .iter()
                .zip(facts.verdicts)
                .zip(facts.listed.iter().zip(facts.places));
            for (i, ((word, verdict), (listed, place))) in facts_of.enumerate() {
                if word.shape != Shape::Lower
                    || word.script != Script::Latin
                    || *verdict != Verdict::Correct
                    || *listed
                    || DocFacts::code(word, *place)
                    || DocFacts::fixture(facts.strings, *place)
                {
                    continue;
                }
                let written = &facts.text[word.range];
                let Some(spelling) = variants.spelling(written) else {
                    continue;
                };
                // A word joined to another by a hyphen is a name's part more often than a choice:
                // `rust-analyzer` was the one finding on the zero corpus that was not a writer's.
                let hyphened = facts.text[..word.range.start().into()].ends_with('-')
                    || facts.text[word.range.end().into()..].starts_with('-');
                if hyphened {
                    continue;
                }
                // Only what one pack's dictionary has and the other's has not, a word of either's
                // vocabulary of software being neither's choice: en-GB's shares `behavior` with
                // en-US's.
                match spelling {
                    Spelling::Ours { theirs: other }
                        if !theirs.dictionary_accepts(written)
                            && ours.dictionary_accepts(written) =>
                    {
                        our_way.push((i, other));
                    }
                    Spelling::Theirs { ours: other }
                        if !ours.dictionary_accepts(written)
                            && theirs.dictionary_accepts(written) =>
                    {
                        their_way.push((i, other));
                    }
                    _ => {}
                }
            }
            let fewer = if Self::clearly_more(our_way.len(), their_way.len()) {
                their_way
            } else if Self::clearly_more(their_way.len(), our_way.len()) {
                our_way
            } else {
                continue;
            };
            for (i, other) in fewer {
                let word = &facts.words[i];
                out.push(Finding {
                    range: word.range,
                    run: word.run,
                    code: self.code(),
                    fixes: vec![other.to_owned()],
                });
            }
        }
    }
}
