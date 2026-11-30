//! TypeScript: comments, JSDoc, the text of strings and templates, and the names a file declares.

use crate::{
    Conventions,
    grammar::{DocTags, Grammar, Lex},
};

#[cfg(test)]
mod tests;

/// Jest, Vitest and Mocha name their tests so; TSX shares them.
pub(crate) const TEST_FILES: &[&str] = &["*.test.*", "*.spec.*", "__tests__/"];

pub(crate) static HOST: Grammar = Grammar {
    id: "typescript",
    language_ids: &["typescript"],
    file_names: &[],
    extensions: &["ts", "mts", "cts"],
    // The query cuts escape sequences out of string spans, and comments have none.
    conventions: Conventions {
        backslash_escapes: false,
        doubled_escapes: false,
        line_comment: Some("//"),
        block_comment: None,
    },
    vocabulary: include_str!("vocabulary.txt"),
    test_files: TEST_FILES,
    generated_files: &[],
    doc_tags: DocTags::NONE,
    one_token_strings_are_values: true,
    lex: Lex {
        rules: include_str!("lex.toml"),
        sample: include_str!("lex_sample.ts"),
    },
    cut: &[],
};
