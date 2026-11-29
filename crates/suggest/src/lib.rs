//! Candidates for one word, ranked: every enabled pack's for the word's script, and the project's
//! own words. Never called while producing diagnostics.
//!
//! See `docs/01-architecture.md` §8. The project's words are what it declares and what its words
//! files list: `Kubeflowmsh` is one edit from the `Kubeflowmesh` a file declares, which no
//! dictionary has, and was offered nothing.

use orthra_dict::{Candidate, edits};
use orthra_packs::Packs;
use orthra_text::script::Script;

#[cfg(test)]
mod tests;

/// Where a candidate comes from, in the order candidates as near are offered: the project's word
/// first, since a word one edit from a name the project chose is most likely that name, then each
/// pack in the order the settings enable them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    Project,
    Pack(usize),
}

/// The corrections for `word`, best first, at most `limit`: every pack's for its script, and the
/// words in `project` (lower case, as the project's words are kept) within an edit of a word of
/// four letters or fewer, or two of a longer one.
///
/// The nearest come first, and among those as near the project's before the packs', each pack's
/// in its own order. A word one edit away is offered without those two away, as each pack does on
/// its own: with en-US and en-GB both on, `favourit` gets en-GB's `favourite` and not en-US's
/// `favorite`, two edits off. A known typo the project declares is never offered, and a word
/// offered twice is offered once.
pub fn suggest<'a>(
    word: &str,
    packs: &Packs,
    project: impl IntoIterator<Item = &'a str>,
    limit: usize,
) -> Vec<String> {
    let script = Script::of(word);
    let mut ranked: Vec<(u32, Source, usize, String)> = Vec::new();
    let mut from_project = project_near(word, packs, script, project);
    // The project's words come out of a set filled on several threads: ordered by their spelling
    // among those as near, so the corrections are a function of the words and not of the order
    // they were learned in (`CLAUDE.md` §1.2).
    from_project.sort();
    ranked.extend(
        from_project
            .into_iter()
            .enumerate()
            .map(|(at, (edits, shown))| (edits, Source::Project, at, shown)),
    );
    let mut offered = Vec::new();
    for (index, pack) in packs.for_script(script).enumerate() {
        offered.clear();
        pack.suggest(word, limit, &mut offered);
        ranked.extend(
            offered
                .drain(..)
                .enumerate()
                .map(|(at, Candidate { word, edits, .. })| (edits, Source::Pack(index), at, word)),
        );
    }
    ranked.sort_by_key(|(edits, source, at, _)| (*edits, *source, *at));
    // Two words offered for one run together are not the nearest, as in each pack.
    let nearest = ranked
        .iter()
        .find(|(.., shown)| !shown.contains(' '))
        .map(|(edits, ..)| *edits);
    let mut corrections: Vec<String> = Vec::new();
    for (edits, _, _, shown) in ranked {
        if nearest == Some(1) && edits > 1 {
            break;
        }
        if corrections.len() == limit {
            break;
        }
        let lower = shown.to_lowercase();
        if !corrections
            .iter()
            .any(|known| known.to_lowercase() == lower)
        {
            corrections.push(shown);
        }
    }
    corrections
}

/// The project's words near `word`, each with its distance and written in `word`'s case. A known
/// typo is left out: a test's `fn fix_recieve` declares `recieve`, which is no correction.
fn project_near<'a>(
    word: &str,
    packs: &Packs,
    script: Script,
    project: impl IntoIterator<Item = &'a str>,
) -> Vec<(u32, String)> {
    let lower: Vec<char> = word.chars().flat_map(char::to_lowercase).collect();
    let near: u32 = if lower.len() <= 4 { 1 } else { 2 };
    let ascii = word.is_ascii();
    let (mut entry, mut rows) = (Vec::new(), Vec::new());
    let mut found = Vec::new();
    for known in project {
        // Most words are too long or too short to be near, and are passed over without a table:
        // by their bytes, which for two words in ASCII are their letters, and otherwise allowing a
        // letter four. The project's words cost a suggestion about 0.1 ms, on phrost and helix
        // with every name they declare (2026-11-29, en-US alone: 0.98 -> 1.08 ms and 0.85 ->
        // 0.91). Asking en-GB as well as en-US is what doubles one, to about 1.8 ms.
        let most = if ascii && known.is_ascii() {
            near as usize
        } else {
            4 * near as usize
        };
        if known.len().abs_diff(word.len()) > most {
            continue;
        }
        entry.clear();
        entry.extend(known.chars());
        let Some(edits) = edits::within(&lower, &entry, near, &mut rows) else {
            continue;
        };
        if edits == 0
            || packs
                .for_script(script)
                .any(|pack| pack.known_typo(known).is_some())
        {
            continue;
        }
        found.push((edits, in_case_of(word, known)));
    }
    found
}

/// `known`, a word in lower case, written in `word`'s case: all capitals for a word in capitals,
/// a capital first for a word that starts with one.
fn in_case_of(word: &str, known: &str) -> String {
    let mut letters = word.chars().filter(|c| c.is_alphabetic());
    let first = letters.next();
    if first.is_some_and(char::is_uppercase)
        && letters.clone().count() > 0
        && letters.all(char::is_uppercase)
    {
        return known.to_uppercase();
    }
    if first.is_some_and(char::is_uppercase) {
        let mut chars = known.chars();
        return chars
            .next()
            .map(|c| c.to_uppercase().chain(chars).collect())
            .unwrap_or_default();
    }
    known.to_owned()
}
