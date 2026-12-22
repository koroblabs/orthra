use orthra_hosts::SpanKind;
use orthra_lexicon::Verdict;
use orthra_packs::Packs;
use orthra_segment::{Shape, Word};
use orthra_text::{TextRange, TextSize, script::Script};

use super::InconsistentSpelling;
use crate::{Check, DocFacts, Strings};

/// The findings in `text`, prose words cut at whatever is not a letter, as the segmenter cuts
/// English, all of them accepted, with `packs` enabled and the words in `listed` accepted by a list.
fn found(text: &str, tags: &[&str], listed: &[&str]) -> String {
    let (packs, _) = Packs::load(tags, None).unwrap();
    let mut words = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (c.is_alphabetic(), start) {
            (true, None) => start = Some(at),
            (false, Some(from)) => {
                let range = TextRange::new(TextSize::new(from as u32), TextSize::new(at as u32));
                let shape = if text[range].chars().all(char::is_lowercase) {
                    Shape::Lower
                } else {
                    Shape::Title
                };
                words.push(Word {
                    range,
                    script: Script::Latin,
                    shape,
                    code: false,
                    run: range,
                });
                start = None;
            }
            _ => {}
        }
    }
    let verdicts = vec![Verdict::Correct; words.len()];
    let places = vec![SpanKind::Prose; words.len()];
    let listed: Vec<bool> = words
        .iter()
        .map(|word| listed.contains(&&text[word.range]))
        .collect();
    let facts = DocFacts {
        text,
        spans: &[],
        words: &words,
        verdicts: &verdicts,
        places: &places,
        listed: &listed,
        strings: Strings::Text,
        packs: &packs,
    };
    let mut out = Vec::new();
    InconsistentSpelling.run(&facts, &mut out);
    let shown: Vec<String> = out
        .iter()
        .map(|finding| format!("{} -> {}", &text[finding.range], finding.fixes.join(", ")))
        .collect();
    format!("{text}: [{}]", shown.join("; "))
}

#[test]
fn the_words_written_the_way_that_clearly_loses_are_told() {
    let both = &["en-US", "en-GB"];
    let got = [
        // Three British, one American: the American is the odd one.
        found(
            "the colour of the centre and the center of the colour",
            both,
            &[],
        ),
        found("a color a center a behavior and a centre", both, &[]),
        // Six to two is as clear: both are told.
        found(
            "colour centre behaviour honour neighbour labelled color center",
            both,
            &[],
        ),
        // Two to one is not, nor five to two, nor as many each way: there is no telling which was
        // meant.
        found("the colour of the centre and the center", both, &[]),
        found(
            "colour centre behaviour honour neighbour color center",
            both,
            &[],
        ),
        found("color then colour", both, &[]),
        // One way, either: nothing to say.
        found("the colour of the centre", both, &[]),
        found("the color of the center", both, &[]),
    ];
    expect_test::expect![[r#"
        the colour of the centre and the center of the colour: [center -> centre]
        a color a center a behavior and a centre: [centre -> center]
        colour centre behaviour honour neighbour labelled color center: [color -> colour; center -> centre]
        the colour of the centre and the center: []
        colour centre behaviour honour neighbour color center: []
        color then colour: []
        the colour of the centre: []
        the color of the center: []"#]]
    .assert_eq(&got.join("\n"));
}

#[test]
fn what_is_not_the_writers_choice_is_no_evidence() {
    let both = &["en-US", "en-GB"];
    let got = [
        // A listed word is meant as written.
        found("colour centre behaviour center", both, &["center"]),
        // A capital: a name or a heading's, not prose.
        found("colour centre behaviour Center", both, &[]),
        // Joined by a hyphen: a name's part, `rust-analyzer`.
        found("colour centre behaviour rust-analyzer", both, &[]),
        // en-US alone has no other way to compare with: `colour` is its unknown word, said apart.
        found("colour centre behaviour center", &["en-US"], &[]),
    ];
    expect_test::expect![[r#"
        colour centre behaviour center: []
        colour centre behaviour Center: []
        colour centre behaviour rust-analyzer: []
        colour centre behaviour center: []"#]]
    .assert_eq(&got.join("\n"));
}
