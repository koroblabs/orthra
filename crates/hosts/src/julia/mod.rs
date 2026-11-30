//! Julia: comments, docstrings, the text of strings, and the names a file declares.

use crate::{
    Conventions,
    grammar::{DocTags, Grammar, Lex},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: Grammar = Grammar {
    id: "julia",
    language_ids: &["julia"],
    file_names: &[],
    extensions: &["jl"],
    // An escape and a `$interpolation` are cut out of the string's content.
    conventions: Conventions {
        backslash_escapes: true,
        doubled_escapes: false,
        line_comment: Some("#"),
        block_comment: Some(("#=", "=#")),
    },
    vocabulary: include_str!("vocabulary.txt"),
    test_files: &["test/", "runtests.jl"],
    generated_files: &[],
    doc_tags: DocTags::NONE,
    // `"key"`, `"%d"`, `"data.csv"`: a string of one token is a name, a format or a path.
    one_token_strings_are_values: true,
    lex: Lex {
        rules: include_str!("lex.toml"),
        sample: include_str!("lex_sample.jl"),
    },
    cut: &[],
};
