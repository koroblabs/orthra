//! Elixir: comments, the Markdown of `@doc`, `@moduledoc` and `@typedoc`, the text of strings, and
//! the names a file declares.

use crate::{
    Conventions,
    grammar::{DocTags, Grammar, Lex},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: Grammar = Grammar {
    id: "elixir",
    language_ids: &["elixir"],
    // `mix.lock` is a tool's file: no host claims it.
    file_names: &[],
    extensions: &["ex", "exs"],
    // The grammar makes every escape and every interpolation of a string a node of its own, so the
    // query cuts them out and a backslash is never left inside a piece.
    conventions: Conventions {
        backslash_escapes: false,
        doubled_escapes: false,
        line_comment: Some("#"),
        block_comment: None,
    },
    vocabulary: include_str!("vocabulary.txt"),
    test_files: &["*_test.exs", "test_helper.exs", "test/"],
    // Zed reads `mix.lock` as Elixir, and it is the lock mix writes: names and hashes.
    generated_files: &["mix.lock"],
    doc_tags: DocTags::NONE,
    one_token_strings_are_values: true,
    lex: Lex {
        rules: include_str!("lex.toml"),
        sample: include_str!("lex_sample.ex"),
    },
    cut: &[],
};
