//! Lua: comments, LuaLS doc comments, the text of strings, and the names a file declares.

use crate::{
    Conventions,
    grammar::{DocTags, Grammar, Lex},
};

#[cfg(test)]
mod tests;

pub(crate) static HOST: Grammar = Grammar {
    id: "lua",
    language_ids: &["lua"],
    file_names: &[".luacheckrc", ".luarc.lua"],
    extensions: &["lua"],
    // An escape stays inside the string's content, so segmentation has to know
    // `"\n"` is one.
    conventions: Conventions {
        backslash_escapes: true,
        doubled_escapes: false,
        line_comment: Some("--"),
        block_comment: Some(("--[[", "]]")),
    },
    vocabulary: include_str!("vocabulary.txt"),
    test_files: &["*_spec.lua", "spec/", "test/"],
    generated_files: &[],
    // LuaLS annotations: `---@param name type description`, `---@return type name description`.
    doc_tags: DocTags {
        typed: &[
            "param", "return", "type", "field", "alias", "class", "generic", "cast", "overload",
            "operator", "vararg",
        ],
        unread: &[
            "diagnostic",
            "module",
            "meta",
            "source",
            "version",
            "see",
            "async",
            "nodiscard",
            "private",
            "protected",
            "package",
            "public",
            "enum",
        ],
        ..DocTags::NONE
    },
    one_token_strings_are_values: true,
    lex: Lex {
        rules: include_str!("lex.toml"),
        sample: include_str!("lex_sample.lua"),
    },
    cut: &[],
};
