//! F#.

use crate::{
    Conventions,
    grammar::{DocTags, Grammar, Lex},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: Grammar = Grammar {
    id: "fsharp",
    language_ids: &["fsharp"],
    file_names: &[],
    extensions: &["fs", "fsi", "fsx", "fsscript"],
    // A string has its escapes in its text, as the grammar gives it no content node.
    conventions: Conventions {
        backslash_escapes: true,
        doubled_escapes: false,
        line_comment: Some("//"),
        block_comment: Some(("(*", "*)")),
    },
    vocabulary: include_str!("vocabulary.txt"),
    test_files: &["*Test.fs", "*Tests.fs", "Tests/"],
    generated_files: &[],
    doc_tags: DocTags::NONE,
    one_token_strings_are_values: true,
    lex: Lex {
        rules: include_str!("lex.toml"),
        sample: include_str!("lex_sample.fs"),
    },
    cut: &[],
};
