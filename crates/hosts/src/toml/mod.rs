//! TOML: comments, the text of strings, and keys.

use crate::{
    Conventions,
    grammar::{DocTags, Grammar, Lex},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: Grammar = Grammar {
    id: "toml",
    language_ids: &["toml"],
    file_names: &[],
    extensions: &["toml"],
    // A basic string's `\n` is an escape. A literal string has none, and a backslash in it is most
    // often a Windows path, which is not words either way.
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
    // `"derive"`, `"source.ocaml"`, `"1.2"`: TOML's strings are values, and its text has spaces.
    one_token_strings_are_values: true,
    lex: Lex {
        rules: include_str!("lex.toml"),
        sample: include_str!("lex_sample.toml"),
    },
    cut: &[],
};
