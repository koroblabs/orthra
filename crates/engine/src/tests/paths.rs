//! Words a slash joins, and a path's, on the whole pipeline, through every dimension.

use expect_test::expect;

use super::dimensions::check;

/// `phrost` is no dictionary's word, and a path may name it; a known typo is told there.
#[test]
fn a_known_typo_beside_a_slash() {
    check(
        r#"
        //- /notes.md
        What to inlcude/exclude is in docs/phrost/setup, not in koroblabs/phrost.
        "#,
        &[
            ("inlcude", "include"),
            ("setup", "encyrption"),
            ("What to ", ""),
        ],
        expect![[r#"
            > What to inlcude/exclude is in docs/phrost/setup, not in koroblabs/phrost.
                      ^^^^^^^ known-typo -> include
        "#]],
    );
}
