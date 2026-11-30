//! Swift: comments, the text of string literals, and the names a file declares.

use crate::{
    Conventions,
    grammar::{DocTags, Grammar, Lex},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: Grammar = Grammar {
    id: "swift",
    language_ids: &["swift"],
    file_names: &[],
    // `Package.swift` is covered by the extension.
    extensions: &["swift"],
    // The grammar cuts a string's escapes (`\n`, `\u{1F600}`, `\(value)`) out of its text, so the
    // segmenter never sees a backslash.
    conventions: Conventions {
        backslash_escapes: false,
        doubled_escapes: false,
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
    },
    vocabulary: include_str!("vocabulary.txt"),
    test_files: &["*Tests.swift", "*Test.swift", "Tests/"],
    generated_files: &["*.pb.swift", "*.grpc.swift"],
    doc_tags: DocTags::NONE,
    one_token_strings_are_values: true,
    lex: Lex {
        rules: include_str!("lex.toml"),
        sample: include_str!("lex_sample.swift"),
    },
    cut: &[],
};
