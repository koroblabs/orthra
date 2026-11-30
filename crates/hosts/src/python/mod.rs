//! Python: comments, docstrings, the text of string literals, and the names a file declares.

use crate::{
    Conventions,
    grammar::{DocTags, Grammar, Lex},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: Grammar = Grammar {
    id: "python",
    language_ids: &["python"],
    file_names: &[],
    extensions: &["py", "pyi"],
    // An escape stays *inside* the string's content, so the lexer cannot cut it out, as Rust's
    // does: segmentation has to know `"\n"` is an escape.
    conventions: Conventions {
        backslash_escapes: true,
        doubled_escapes: false,
        line_comment: Some("#"),
        block_comment: None,
    },
    vocabulary: include_str!("vocabulary.txt"),
    test_files: &["test_*.py", "*_test.py", "conftest.py"],
    generated_files: &["*_pb2.py", "*_pb2_grpc.py", "*_pb2.pyi"],
    doc_tags: DocTags::NONE,
    one_token_strings_are_values: true,
    lex: Lex {
        rules: include_str!("lex.toml"),
        sample: include_str!("lex_sample.py"),
    },
    cut: &[],
};
