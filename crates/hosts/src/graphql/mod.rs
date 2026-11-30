//! GraphQL: comments, descriptions, and the names a schema or an operation declares.

use crate::{
    Conventions,
    grammar::{DocTags, Grammar, Lex},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: Grammar = Grammar {
    id: "graphql",
    language_ids: &["graphql", "gql"],
    file_names: &[],
    extensions: &["graphql", "gql", "graphqls"],
    // A description's `\n` and `\"` are escapes; a block string's body has none but `\"""`.
    conventions: Conventions {
        backslash_escapes: true,
        doubled_escapes: false,
        line_comment: Some("#"),
        block_comment: None,
    },
    vocabulary: include_str!("vocabulary.txt"),
    test_files: &[],
    generated_files: &[],
    doc_tags: DocTags::NONE,
    one_token_strings_are_values: false,
    lex: Lex {
        rules: include_str!("lex.toml"),
        sample: include_str!("lex_sample.graphql"),
    },
    cut: &[],
};
