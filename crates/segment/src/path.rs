//! What is read of a path, and of words a slash joins.

use orthra_text::TextSize;

use crate::{Rules, Scratch, Splitter, Word, never_a_word};

/// The letters a word of a path has at least to be checked. Shorter, the known typos are names
/// there: of 54 different ones in 101 000 files of crates' sources, `Ser/de`, `sys/target_nto.h`,
/// `proj/grad/lod/offset` (2026-12-22).
const PATH_LETTERS: usize = 6;

impl Scratch {
    /// The words of a path, or of words a slash joins, `inlcude/exclude`, marked as code: held to
    /// known typos, since a path names what may really be spelled so. Only a part of letters alone,
    /// a directory's name or a word, and only a word of [`PATH_LETTERS`] or more.
    ///
    /// Read as prose they were 31 findings on the zero corpus for 5 to 8 of the typo sample's typos
    /// (2026-11-06). Held to known typos, they are 7 of its typos and one finding there,
    /// `Intialize`, and 25 different ones in 101 000 files of crates' sources, all but about three
    /// of them real (2026-12-22).
    pub(crate) fn path(&mut self, path: &str, base: usize, rules: &Rules<'_>, out: &mut Vec<Word>) {
        let not_a_path = |c: char| "@*?[]{}$%=\\:".contains(c);
        // `github.com/owner/name` is an address, whose names are somebody else's.
        let address = path.split('/').next().is_some_and(|first| {
            first.contains('.') && first.contains(|c: char| c.is_alphanumeric())
        });
        if address || path.contains(not_a_path) {
            return;
        }
        let first = out.len();
        let mut from = 0;
        for part in path.split('/') {
            let named = part
                .chars()
                .all(|c| c.is_alphabetic() || matches!(c, '-' | '_' | '(' | ')'));
            if named && part.len() >= PATH_LETTERS && !never_a_word(part) {
                Splitter {
                    text: part,
                    base: base + from,
                    rules,
                    out,
                    scratch: self,
                }
                .run();
            }
            from += part.len() + 1;
        }
        let text = |word: &Word| {
            let at = |size: TextSize| usize::from(size) - base;
            &path[at(word.range.start())..at(word.range.end())]
        };
        let mut read = first;
        for i in first..out.len() {
            if text(&out[i]).chars().count() >= PATH_LETTERS {
                out[read] = Word {
                    code: true,
                    ..out[i]
                };
                read += 1;
            }
        }
        out.truncate(read);
    }
}
