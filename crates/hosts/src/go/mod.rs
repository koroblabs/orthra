//! Go: comments, the text of string literals, and the names a file declares.

use crate::{
    Conventions,
    tree_sitter_host::{DocTags, Grammar, LanguageSource, Lex, TreeSitterHost},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: TreeSitterHost = TreeSitterHost::new(Grammar {
    id: "go",
    language_ids: &["go"],
    file_names: &[],
    extensions: &["go"],
    // The query cuts escape sequences out of interpreted strings. A comment and a raw string write
    // them out as text, `"\ngoroutine"` and `` `\ufffd` ``: read as escapes, they glued a letter
    // to a word (11 findings in the standard library, 2026-11-09). An escape takes only its own
    // letters, so a raw string's `\d` and a path's `\Users` keep theirs.
    conventions: Conventions {
        backslash_escapes: true,
        doubled_escapes: false,
        line_comment: Some("//"),
        block_comment: None,
    },
    language: LanguageSource::Constant(tree_sitter_go::LANGUAGE),
    query: include_str!("spell.scm"),
    vocabulary: include_str!("vocabulary.txt"),
    test_files: &["*_test.go", "testdata/"],
    generated_files: &["*.pb.go"],
    doc_tags: DocTags::NONE,
    one_token_strings_are_values: true,
    lex: Some(Lex {
        rules: include_str!("lex.toml"),
        sample: include_str!("lex_sample.go"),
        replaces: true,
    }),
});
