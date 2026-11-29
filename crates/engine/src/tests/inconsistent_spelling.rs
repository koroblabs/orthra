//! `inconsistent-spelling` on the whole pipeline, with both Englishes on, through every dimension.

use expect_test::expect;

use super::dimensions::check;

/// The prose is British but for one word. The heading's capital and the code span are not the
/// writer's choice, and say nothing.
#[test]
fn a_markdown_file_written_british_but_for_one_word() {
    check(
        r#"
        //- /README.md lang=en-US,en-GB
        # Color themes

        The colour of a theme is set in its file, and its centre colour is the background.

        Set `color` in the file, as the behavior of the old format was.
        "#,
        &[
            ("centre colour", "center color"),
            ("center color", "centre colour"),
        ],
        expect![[r#"
            > # Color themes
            >
            > The colour of a theme is set in its file, and its centre colour is the background.
            >
            > Set `color` in the file, as the behavior of the old format was.
                                              ^^^^^^^^ inconsistent-spelling -> behaviour
        "#]],
    );
}

/// Docs written British but for one word. The names are code, whatever they spell.
#[test]
fn a_rust_doc_comment_written_british_but_for_one_word() {
    check(
        r#"
        //- /src/lib.rs lang=en-US,en-GB
        /// The colour of the centre, and the behaviour of its neighbour.
        /// The center is where it starts.
        pub fn set_color(color: u32) -> u32 {
            color
        }
        "#,
        &[("center", "centre"), ("centre is", "center is")],
        expect![[r#"
            > /// The colour of the centre, and the behaviour of its neighbour.
            > /// The center is where it starts.
                      ^^^^^^ inconsistent-spelling -> centre
            > pub fn set_color(color: u32) -> u32 {
            >     color
            > }
        "#]],
    );
}
