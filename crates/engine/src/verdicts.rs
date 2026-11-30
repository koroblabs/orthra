//! Each word's verdict, and what an open document keeps of them for its next check: a word a
//! keystroke left alone, read under the same rules, has the verdict it had. Most of a keystroke in
//! a large file was judging again the words it did not touch.
//!
//! A verdict reads the word, its span's kind, and what the document and the engine say is a word:
//! the document's own declarations and directives, the words files, what the project declares, the
//! packs. A kept verdict is taken only when the word came back from a span the edits left alone,
//! the document holds no directive, and the engine is the one that judged it, unchanged since: its
//! stamp, which every change to what it accepts renews. What the document declares is read by one
//! question, whether it declares an unknown word that is not itself a declaration: when the
//! declarations changed, a word that asked it is judged again, and every other keeps its verdict.
//! A keystroke in a key of helix's `languages.toml` changed them, and judging its 10 000 words
//! again cost 1.2 ms (2026-11-30).

use std::sync::atomic::{AtomicU64, Ordering};

use orthra_hosts::SpanKind;
use orthra_lexicon::Verdict;
use orthra_segment::Word;
use rustc_hash::FxHashSet;

use crate::{
    Engine, Parsed, Why,
    judge::{Directives, Judge, local_hash, lowered},
};

/// A stamp no engine has had: what an engine takes when it is made, and again whenever what it
/// accepts changes.
pub(crate) fn fresh_stamp() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// What an open document's last check judged: each kept word's verdict and whether a list named
/// it, in the order of the words its spans kept, and what they were judged under.
#[derive(Debug, Default)]
pub(crate) struct KeptVerdicts {
    stamp: u64,
    local: FxHashSet<u64>,
    verdicts: Vec<Option<Kept>>,
}

/// A kept word's verdict, whether a list named it, and whether it asked what the document
/// declares: an unknown word outside a declaration, or one the document's declaring accepted.
#[derive(Debug, Clone, Copy)]
struct Kept {
    verdict: Verdict,
    listed: bool,
    asked_local: bool,
}

/// The words of a check, and where each came from: its index among the words the document kept
/// before this check, if a span the edits left alone gave it back (`u32::MAX` if not), and its
/// index among the words the document keeps now.
pub(crate) struct Origins {
    pub(crate) old: Vec<u32>,
    pub(crate) new: Vec<u32>,
    /// How many words the document keeps now.
    pub(crate) kept: usize,
}

impl Engine {
    /// Each word's verdict, and whether a list named it: judged now, or, for an open document,
    /// taken from its last check where nothing it reads has changed.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn verdicts(
        &mut self,
        text: &str,
        host: &'static str,
        words: &[Word],
        places: &[SpanKind],
        local: FxHashSet<u64>,
        directives: &Directives,
        kept: Option<(&mut Parsed, Origins)>,
    ) -> (Vec<Verdict>, Vec<bool>) {
        let judge = Judge {
            packs: &self.packs,
            words_files: &self.words,
            directives,
            host_words: self.host_words.get(host),
            local: &local,
            declared: &self.declared,
        };
        let lexicon = &mut self.lexicon;
        let stamp = self.stamp;
        let (mut parsed, origins) = match kept {
            Some((parsed, origins)) => (Some(parsed), Some(origins)),
            None => (None, None),
        };
        let reusable = parsed
            .as_ref()
            .is_some_and(|parsed| parsed.verdicts.stamp == stamp && directives.is_empty());
        // When the document declares other names, a verdict that asked about one of them is
        // judged again: the names declared then and not now, or now and not then.
        let changed_local: Option<FxHashSet<u64>> = parsed
            .as_ref()
            .filter(|parsed| parsed.verdicts.local != local)
            .map(|parsed| {
                parsed
                    .verdicts
                    .local
                    .symmetric_difference(&local)
                    .cloned()
                    .collect()
            });
        let stays = |kept: &Kept, word: &Word| {
            !kept.asked_local
                || changed_local
                    .as_ref()
                    .is_none_or(|changed| !changed.contains(&local_hash(&lowered(text, word))))
        };
        let old = parsed
            .as_ref()
            .filter(|_| reusable)
            .map(|parsed| &parsed.verdicts.verdicts);
        let mut asked = Vec::with_capacity(words.len());
        let (verdicts, listed): (Vec<Verdict>, Vec<bool>) = words
            .iter()
            .zip(places)
            .enumerate()
            .map(|(i, (word, place))| {
                let kept = old.zip(origins.as_ref()).and_then(|(old, origins)| {
                    let from = *origins.old.get(i)?;
                    old.get(from as usize)
                        .copied()
                        .flatten()
                        .filter(|kept| stays(kept, word))
                });
                let kept = kept.unwrap_or_else(|| {
                    let (verdict, why) = judge.verdict(lexicon, text, word, *place);
                    Kept {
                        verdict,
                        listed: why.is_listed(),
                        asked_local: why == Why::DeclaredHere
                            || verdict == Verdict::Unknown && *place != SpanKind::Declaration,
                    }
                });
                asked.push(kept.asked_local);
                (kept.verdict, kept.listed)
            })
            .unzip();
        if let (Some(parsed), Some(origins)) = (parsed.as_mut(), origins) {
            let mut kept = vec![None; origins.kept];
            for (((at, verdict), listed), asked_local) in
                origins.new.iter().zip(&verdicts).zip(&listed).zip(asked)
            {
                if let Some(slot) = kept.get_mut(*at as usize) {
                    *slot = Some(Kept {
                        verdict: *verdict,
                        listed: *listed,
                        asked_local,
                    });
                }
            }
            parsed.verdicts = KeptVerdicts {
                stamp,
                local,
                verdicts: kept,
            };
        }
        (verdicts, listed)
    }
}
