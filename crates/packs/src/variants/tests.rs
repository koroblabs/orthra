use expect_test::expect;

use super::{Spelling, Variants};
use crate::Packs;

#[test]
fn a_word_is_one_packs_spelling_or_the_others_or_neither() {
    let variants = Variants::new("en-US", "# a comment\ncolor\tcolour\ncenter\tcentre\n").unwrap();
    let got: Vec<String> = ["colour", "color", "centre", "the", "Colour", "col"]
        .map(|word| format!("{word}: {:?}", variants.spelling(word)))
        .to_vec();
    expect![[r#"
        colour: Some(Ours { theirs: "color" })
        color: Some(Theirs { ours: "colour" })
        centre: Some(Ours { theirs: "center" })
        the: None
        Colour: None
        col: None"#]]
    .assert_eq(&got.join("\n"));
}

#[test]
fn a_row_of_another_shape_is_refused_with_its_line() {
    let err = Variants::new("en-US", "color\tcolour\ncenter centre\n").unwrap_err();
    expect![[r#"line 2: not two words with a tab between: "center centre""#]].assert_eq(&err);
}

/// en-GB's, from VarCon: what `inconsistent-spelling` reads with both Englishes on.
#[test]
fn en_gb_writes_its_own_way_what_en_us_writes_another() {
    let packs = Packs::builtin(&["en-GB"]).unwrap();
    let variants = packs.iter().next().unwrap().variants().unwrap();
    let got: Vec<String> = [
        "colour",
        "behaviour",
        "centre",
        "travelling",
        "color",
        "analyze",
        "organise",
        "organize",
        "licence",
        "program",
    ]
    .map(|word| format!("{word}: {:?}", variants.spelling(word)))
    .to_vec();
    expect![[r#"
        of en-US
        colour: Some(Ours { theirs: "color" })
        behaviour: Some(Ours { theirs: "behavior" })
        centre: Some(Ours { theirs: "center" })
        travelling: Some(Ours { theirs: "traveling" })
        color: Some(Theirs { ours: "colour" })
        analyze: Some(Theirs { ours: "analyse" })
        organise: None
        organize: None
        licence: None
        program: None"#]]
    .assert_eq(&format!("of {}\n{}", variants.of(), got.join("\n")));
    assert!(matches!(
        variants.spelling("color"),
        Some(Spelling::Theirs { ours: "colour" })
    ));
}
