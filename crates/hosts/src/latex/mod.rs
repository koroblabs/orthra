//! LaTeX: its text, its comments, and what its commands' arguments say, and not its math, its
//! code, nor a key, a path or a package a command names. Only the lexer reads it.

use crate::{
    Conventions,
    grammar::{Grammar, Lex},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: Grammar = Grammar {
    id: "latex",
    language_ids: &["latex", "tex"],
    file_names: &[],
    // A package's or a class's source, `.sty` and `.cls`, is code, and not read.
    extensions: &["tex", "ltx", "latex"],
    conventions: Conventions {
        backslash_escapes: false,
        doubled_escapes: false,
        line_comment: Some("%"),
        block_comment: None,
    },
    lex: Lex {
        rules: include_str!("lex.toml"),
        sample: include_str!("lex_sample.tex"),
    },
    vocabulary: include_str!("vocabulary.txt"),
    test_files: &[],
    generated_files: &[],
    doc_tags: crate::sweep::DocTags::NONE,
    one_token_strings_are_values: false,
    cut: &[],
};
