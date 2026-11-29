use expect_test::expect;
use orthra_packs::Packs;

use crate::suggest;

/// Every pack for the word's script is asked, each in its order among those as near, and one edit
/// away keeps two away out of the list.
#[test]
fn every_pack_for_the_script_is_asked() {
    let both = Packs::builtin(&["en-US", "en-GB"]).unwrap();
    let got: Vec<String> = ["favourit", "colur", "leter"]
        .iter()
        .map(|word| format!("{word} -> {}", suggest(word, &both, [], 5).join(", ")))
        .collect();
    expect![[r#"
        favourit -> favourite, favour it
        colur -> color, colour
        leter -> later, letter, liter, deter, meter"#]]
    .assert_eq(&got.join("\n"));
}

/// A word the project declares or lists is offered, first among those as near and in the case of
/// the word written; a known typo it declares is not, nor a word too far.
#[test]
fn the_projects_words_are_offered_first_among_those_as_near() {
    let packs = Packs::builtin(&["en-US"]).unwrap();
    let project = [
        "kubeflowmesh",
        "tracewright",
        "recieve",
        "letera",
        "farawayname",
    ];
    let got: Vec<String> = [
        "Kubeflowmsh",
        "KUBEFLOWMSH",
        "tracewrigt",
        "recieved",
        "leter",
        "farawy",
    ]
    .iter()
    .map(|word| format!("{word} -> {}", suggest(word, &packs, project, 5).join(", ")))
    .collect();
    expect![[r#"
        Kubeflowmsh -> Kubeflowmesh
        KUBEFLOWMSH -> KUBEFLOWMESH
        tracewrigt -> tracewright
        recieved -> received, relieved
        leter -> letera, later, letter, liter, deter
        farawy -> faraway"#]]
    .assert_eq(&got.join("\n"));
}
