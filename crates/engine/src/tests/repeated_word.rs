//! `repeated-word` on the whole pipeline, through every dimension.

use expect_test::expect;

use super::dimensions::check;

/// Across a doc comment's lines and within one. The code between them, a string and a name in
/// backticks say nothing.
#[test]
fn a_rust_comment_that_writes_a_word_twice() {
    check(
        r#"
        //- /src/lib.rs
        /// Returns the first of the
        /// the two, or `a a` when when there is one.
        pub fn first() -> &'static str {
            // What it is is up to to the caller.
            "the the"
        }
        "#,
        &[
            ("when when", "when"),
            ("the two", "two"),
            ("two", "the two"),
        ],
        expect![[r#"
            > /// Returns the first of the
                                       ^^^ repeated-word -> the
            /// (+1 lines)
            > /// the two, or `a a` when when there is one.
                                    ^^^^^^^^^ repeated-word -> when
            > pub fn first() -> &'static str {
            >     // What it is is up to to the caller.
                                      ^^^^^ repeated-word -> to
            >     "the the"
            > }
        "#]],
    );
}

#[test]
fn a_markdown_paragraph_that_writes_a_word_twice() {
    check(
        r#"
        //- /README.md
        # The the heading

        A paragraph ends its line with a
        a word its next line starts with.

        - an item of
        - of another, `of of`

        <!-- orthra: ignore-next-line -->
        This is the the line nobody checks.
        "#,
        &[("with a", "with"), ("The the", "The")],
        expect![[r#"
            > # The the heading
                ^^^^^^^ repeated-word -> The
            >
            > A paragraph ends its line with a
                                             ^ repeated-word -> a (+1 lines)
            > a word its next line starts with.
            >
            > - an item of
            > - of another, `of of`
            >
            > <!-- orthra: ignore-next-line -->
            > This is the the line nobody checks.
        "#]],
    );
}

/// A line a directive ignores is ignored by every check, one that reads no verdict too: `сount`
/// here starts with a Cyrillic letter.
#[test]
fn an_ignored_line_has_no_mixed_script_word_either() {
    check(
        r#"
        //- /src/lib.rs
        // orthra: ignore-next-line
        // The сount of it.
        // The сount of the rest.
        "#,
        &[("rest", "others")],
        expect![[r#"
            > // orthra: ignore-next-line
            > // The сount of it.
            > // The сount of the rest.
                     ^^^^^ mixed-script -> count
        "#]],
    );
}
