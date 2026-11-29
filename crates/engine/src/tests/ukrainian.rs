//! Ukrainian on the whole pipeline, through every dimension, with uk-UA installed from the tests'
//! stand-in for dict_uk (`subject::UKRAINIAN`).

use expect_test::expect;

use super::{dimensions::check, subject::UKRAINIAN};

/// The stand-in accepts only what dict_uk does: each of its words is among those `just pack-smoke
/// uk-UA` holds dict_uk itself to accept, on the first line of `corpora/packs/uk-UA.txt`.
#[test]
fn the_stand_in_for_dict_uk_is_held_to_dict_uk() {
    let smoke = include_str!("../../../../corpora/packs/uk-UA.txt");
    let accepted: Vec<String> = smoke
        .lines()
        .next()
        .unwrap_or_default()
        .split(' ')
        .map(|word| word.replace(['’', 'ʼ'], "'"))
        .collect();
    let unchecked: Vec<&str> = UKRAINIAN
        .iter()
        .copied()
        .filter(|word| !accepted.iter().any(|known| known == word))
        .collect();
    assert!(
        unchecked.is_empty(),
        "not in the uk-UA smoke words: {unchecked:?}"
    );
}

/// A doc comment with the apostrophe written all three ways, and two words written as one.
#[test]
fn a_ukrainian_doc_comment_with_three_apostrophes() {
    check(
        r#"
        //- /src/cache.rs lang=en-US,uk-UA
        /// Повертає м'ятний, п’ятий і зʼясований стан кешу.
        /// Будьласка, не викликайте це з потоку UI.
        pub fn cache_state() -> State { State::Ready }
        "#,
        &[("Будьласка", "Будь ласка"), ("п’ятий", "пʼятий")],
        expect![[r#"
            > /// Повертає м'ятний, п’ятий і зʼясований стан кешу.
            > /// Будьласка, не викликайте це з потоку UI.
                  ^^^^^^^^^ unknown-word
            > pub fn cache_state() -> State { State::Ready }
        "#]],
    );
}

/// English and Ukrainian in one comment, each word routed to its own script's pack: an English
/// known typo and a Ukrainian unknown word, side by side.
#[test]
fn english_and_ukrainian_in_one_comment() {
    check(
        r#"
        //- /src/cache.rs lang=en-US,uk-UA
        // Повертає стан кешу і recieve, не превіт.
        fn state() {}
        "#,
        &[("recieve", "receive"), ("превіт", "привіт")],
        expect![[r#"
            > // Повертає стан кешу і recieve, не превіт.
                                      ^^^^^^^ known-typo -> receive
                                                  ^^^^^^ unknown-word
            > fn state() {}
        "#]],
    );
}
