use crate::Packs;

#[test]
fn corrections_come_from_the_dictionary_and_the_vocabulary_nearest_first() {
    let packs = Packs::builtin(&["en-US"]).unwrap();
    let en = packs.iter().next().unwrap();
    let got: Vec<String> = [
        // In the vocabulary alone: no dictionary has it.
        "clodebase",
        // Its casing follows the word written.
        "Clodebase",
        // The dictionary's, its order kept among those as near.
        "leter",
        // A tool's name a letter short.
        "kubctl",
    ]
    .iter()
    .map(|word| {
        let mut out = Vec::new();
        en.suggest(word, 5, &mut out);
        let words: Vec<String> = out.into_iter().map(|candidate| candidate.word).collect();
        format!("{word} -> {}", words.join(", "))
    })
    .collect();
    expect_test::expect![[r#"
        clodebase -> codebase
        Clodebase -> Codebase
        leter -> later, letter, liter, deter, meter
        kubctl -> kubectl"#]]
    .assert_eq(&got.join("\n"));
}

/// en-US's `REP` rows, the misspellings SCOWL expects: what one makes of the word comes before the
/// words as near, however often those are written.
#[test]
fn a_misspelling_the_dictionary_expects_comes_first_among_those_as_near() {
    let packs = Packs::builtin(&["en-US"]).unwrap();
    let en = packs.iter().next().unwrap();
    let got: Vec<String> = ["fone", "Fone", "alot", "nashun"]
        .iter()
        .map(|word| {
            let mut out = Vec::new();
            en.suggest(word, 5, &mut out);
            let words: Vec<String> = out.into_iter().map(|candidate| candidate.word).collect();
            format!("{word} -> {}", words.join(", "))
        })
        .collect();
    expect_test::expect![[r#"
        fone -> phone, fine, done, gone, none
        Fone -> Phone, Fine, Done, Gone, None
        alot -> a lot, lot, plot, slot, allot
        nashun -> nation, Nashua"#]]
    .assert_eq(&got.join("\n"));
}

/// A word run together is offered as its two words, each among the words written most, after the
/// words as near: `befor` gets `before` first. Two words are not the nearest that way, so a word two
/// edits away still comes after them, and a part that is no common word makes no pair.
#[test]
fn a_word_run_together_is_offered_as_its_two_words() {
    let packs = Packs::builtin(&["en-US"]).unwrap();
    let en = packs.iter().next().unwrap();
    let got: Vec<String> = [
        "everytime",
        "Everytime",
        "noone",
        "infact",
        "befor",
        "userstand",
        "patck",
    ]
    .iter()
    .map(|word| {
        let mut out = Vec::new();
        en.suggest(word, 5, &mut out);
        let words: Vec<String> = out.into_iter().map(|candidate| candidate.word).collect();
        format!("{word} -> {}", words.join(", "))
    })
    .collect();
    expect_test::expect![[r#"
        everytime -> every time, overtime
        Everytime -> Every time, Overtime
        noone -> none, noon, noose, Boone, no one
        infact -> infant, infect, intact, infarct, in fact
        befor -> before, befog, be for
        userstand -> user stand, understand, userland
        patck -> pack, patch"#]]
    .assert_eq(&got.join("\n"));
}

#[test]
fn a_plain_word_from_the_vocabulary_waits_for_nothing_nearer_and_a_name_is_offered_regardless() {
    let packs = Packs::builtin(&["en-US"]).unwrap();
    let en = packs.iter().next().unwrap();
    let got: Vec<String> = [
        // The dictionary's `Scheduler` is one edit away, so the vocabulary's `Schedule`, two, waits.
        "Schedulor",
        // The dictionary has `JavaScript` and does not suggest it.
        "javascrpt",
        // The lists of names before the languages' words: `GitHub`, then the package `gitdb`.
        "Githb",
    ]
    .iter()
    .map(|word| {
        let mut out = Vec::new();
        en.suggest(word, 5, &mut out);
        let words: Vec<String> = out.into_iter().map(|candidate| candidate.word).collect();
        format!("{word} -> {}", words.join(", "))
    })
    .collect();
    expect_test::expect![[r#"
        Schedulor -> Scheduler
        javascrpt -> JavaScript
        Githb -> GitHub, Gitdb"#]]
    .assert_eq(&got.join("\n"));
}
