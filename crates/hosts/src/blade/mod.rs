//! Blade, Laravel's templates: a page read as HTML, with Blade's comments, and its code in
//! `{{ ... }}`, `{!! ... !!}`, `@php ... @endphp` and a directive's brackets, `@if ($admin)`, read
//! as PHP's. The lexer reads the PHP in it and the HTML around it.

use crate::{
    Conventions,
    grammar::{Grammar, Lex},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: Grammar = Grammar {
    id: "blade",
    language_ids: &["blade"],
    // Named before PHP's extension is asked: `welcome.blade.php`.
    file_names: &["*.blade.php"],
    extensions: &[],
    conventions: Conventions {
        backslash_escapes: false,
        doubled_escapes: false,
        line_comment: None,
        block_comment: Some(("{{--", "--}}")),
    },
    // HTML's rules, then what Blade adds to them.
    lex: Lex {
        rules: concat!(include_str!("../html/lex.toml"), include_str!("lex.toml")),
        sample: include_str!("lex_sample.blade.php"),
    },
    vocabulary: include_str!("../html/vocabulary.txt"),
    test_files: &[],
    generated_files: &[],
    doc_tags: crate::sweep::DocTags::NONE,
    one_token_strings_are_values: false,
    cut: &[],
};
