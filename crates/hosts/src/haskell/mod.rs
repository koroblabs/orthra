//! Haskell: comments, Haddock, the text of strings, and the names a file declares.

use crate::{
    Conventions,
    grammar::{DocTags, Grammar, Lex},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: Grammar = Grammar {
    id: "haskell",
    language_ids: &["haskell"],
    file_names: &[],
    // `.lhs` is left out: a literate file is prose with code in `>` lines, and the grammar reads it
    // as code.
    extensions: &["hs"],
    // The grammar keeps a string's escapes (`\n`, `\1234`, `\&`) in its text, so the segmenter has
    // to know them.
    conventions: Conventions {
        backslash_escapes: true,
        doubled_escapes: false,
        line_comment: Some("--"),
        block_comment: Some(("{-", "-}")),
    },
    vocabulary: include_str!("vocabulary.txt"),
    test_files: &["test/", "tests/", "*Spec.hs", "*Test.hs", "*Tests.hs"],
    generated_files: &[],
    // Haddock has `@since` and nothing else at the start of a line, and its code is a `>` bird
    // track, which runs to the next blank line.
    doc_tags: DocTags {
        code_lines: &[">"],
        unread: &["since"],
        ..DocTags::NONE
    },
    one_token_strings_are_values: true,
    lex: Lex {
        rules: include_str!("lex.toml"),
        sample: include_str!("lex_sample.hs"),
    },
    cut: &[],
};
