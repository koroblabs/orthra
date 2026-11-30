//! TSX: TypeScript with JSX, whose text between tags is read like a string.

use crate::{
    Conventions,
    grammar::{DocTags, Grammar, Lex},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: Grammar = Grammar {
    id: "tsx",
    language_ids: &["typescriptreact", "tsx"],
    file_names: &[],
    extensions: &["tsx"],
    // The query cuts escape sequences out of string spans, and comments have none.
    conventions: Conventions {
        backslash_escapes: false,
        doubled_escapes: false,
        line_comment: Some("//"),
        block_comment: None,
    },
    vocabulary: include_str!("../typescript/vocabulary.txt"),
    test_files: crate::typescript::TEST_FILES,
    generated_files: &[],
    doc_tags: DocTags::NONE,
    one_token_strings_are_values: true,
    // TypeScript's rules, with JSX.
    lex: Lex {
        rules: concat!("jsx = true\n", include_str!("../typescript/lex.toml")),
        sample: include_str!("lex_sample.tsx"),
    },
    cut: &[],
};
