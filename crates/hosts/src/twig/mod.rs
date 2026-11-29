//! Twig: a page read as HTML, with Twig's comments, and its code in `{{ ... }}` and `{% ... %}`
//! read for its strings and the names it declares. Only the lexer reads it: orthra has no
//! grammar for it.

use crate::{Conventions, lexical_host::LexicalGrammar, tree_sitter_host::Lex};

#[cfg(test)]
mod tests;

pub(crate) static HOST: LexicalGrammar = LexicalGrammar {
    id: "twig",
    language_ids: &["twig"],
    file_names: &[],
    extensions: &["twig"],
    conventions: Conventions {
        backslash_escapes: false,
        doubled_escapes: false,
        line_comment: None,
        block_comment: Some(("{#", "#}")),
    },
    // HTML's rules, then what Twig adds to them.
    lex: Lex {
        rules: concat!(include_str!("../html/lex.toml"), include_str!("lex.toml")),
        sample: include_str!("lex_sample.html.twig"),
        replaces: true,
    },
    vocabulary: include_str!("../html/vocabulary.txt"),
    test_files: &[],
    generated_files: &[],
    // Drupal documents a template in a PHPDoc block inside a comment, `{# /** @file ... */ #}`.
    doc_tags: crate::php::DOC_TAGS,
    one_token_strings_are_values: false,
};

/// Twig's code, inside `{{ ... }}` and `{% ... %}`: its strings, a CSS class's or a key's when they
/// are one token, and the names it sets.
pub(crate) static CODE: LexicalGrammar = LexicalGrammar {
    id: "twig-code",
    language_ids: &[],
    file_names: &[],
    extensions: &[],
    conventions: Conventions {
        backslash_escapes: true,
        doubled_escapes: false,
        line_comment: None,
        block_comment: None,
    },
    lex: Lex {
        rules: include_str!("code.toml"),
        sample: "",
        replaces: true,
    },
    vocabulary: include_str!("../html/vocabulary.txt"),
    test_files: &[],
    generated_files: &[],
    doc_tags: crate::sweep::DocTags::NONE,
    one_token_strings_are_values: true,
};
