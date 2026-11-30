//! R: comments, roxygen doc comments, the text of strings, and the names a file declares.

use crate::{
    Conventions,
    grammar::{DocTags, Grammar, Lex},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: Grammar = Grammar {
    id: "r",
    language_ids: &["r"],
    file_names: &[".Rprofile", "Rprofile.site"],
    // Extensions are lower-cased before they are compared: this is `.R` as well.
    extensions: &["r"],
    // A string's escape is cut out of its content, as Rust's is.
    conventions: Conventions {
        backslash_escapes: true,
        doubled_escapes: false,
        line_comment: Some("#"),
        block_comment: None,
    },
    vocabulary: include_str!("vocabulary.txt"),
    test_files: &["tests/", "test_*.R", "test-*.R", "test_*.r", "test-*.r"],
    generated_files: &[],
    // roxygen2: `#' @param name Description`. `@param` is followed by the name it documents, which
    // a typed tag skips. Every tag below `unread` holds names, topics or code.
    doc_tags: DocTags {
        code: &["examples", "examplesIf", "example", "usage", "rawRd"],
        typed: &["param", "field", "slot"],
        unread: &[
            "aliases",
            "concept",
            "describeIn",
            "docType",
            "eval",
            "evalRd",
            "evalNamespace",
            "export",
            "exportClass",
            "exportMethod",
            "exportPattern",
            "family",
            "import",
            "importClassesFrom",
            "importFrom",
            "importMethodsFrom",
            "include",
            "inherit",
            "inheritDotParams",
            "inheritParams",
            "inheritSection",
            "keywords",
            "method",
            "name",
            "noRd",
            "order",
            "rawNamespace",
            "rdname",
            "S3method",
            "template",
            "templateVar",
            "useDynLib",
        ],
        ..DocTags::NONE
    },
    // `"mpg"`, `"%Y-%m-%d"`, `"data.frame"`: a string of one token is a column, a format or a class.
    one_token_strings_are_values: true,
    lex: Lex {
        rules: include_str!("lex.toml"),
        sample: include_str!("lex_sample.R"),
    },
    cut: &[],
};
