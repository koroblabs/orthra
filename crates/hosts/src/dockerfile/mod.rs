//! Dockerfiles: comments, the prose a `LABEL` carries, and the names a build declares.
//!
//! `RUN`, `CMD` and `ENTRYPOINT` are shell and are not checked. The parser directives on the first
//! lines (`# syntax=`, `# escape=`) are settings, not comments.

use crate::{
    Conventions,
    grammar::{DocTags, Grammar, Lex},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: Grammar = Grammar {
    id: "dockerfile",
    language_ids: &["dockerfile"],
    file_names: &[
        "Dockerfile",
        "Containerfile",
        "Dockerfile.*",
        "Containerfile.*",
        "*.Dockerfile",
        "*.dockerfile",
    ],
    extensions: &["dockerfile"],
    conventions: Conventions {
        backslash_escapes: true,
        doubled_escapes: false,
        line_comment: Some("#"),
        block_comment: None,
    },
    // This grammar publishes a `language()` function and no `LANGUAGE` constant.
    vocabulary: include_str!("vocabulary.txt"),
    test_files: &[],
    generated_files: &[],
    doc_tags: DocTags::NONE,
    one_token_strings_are_values: false,
    lex: Lex {
        rules: include_str!("lex.toml"),
        sample: include_str!("lex_sample.dockerfile"),
    },
    cut: &[],
};
