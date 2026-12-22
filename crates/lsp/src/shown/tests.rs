use expect_test::expect;
use orthra_engine::{CheckCode, Finding};
use orthra_text::{TextRange, TextSize};

use super::Shown;

fn range(start: usize, end: usize) -> TextRange {
    TextRange::new(TextSize::new(start as u32), TextSize::new(end as u32))
}

/// `text` with each of `words` shown as a finding where it is first written.
fn shown(text: &str, words: &[&str]) -> Shown {
    let mut shown = Shown::default();
    shown.publish(
        words
            .iter()
            .map(|word| {
                let at = text.find(word).expect("a word of the text");
                let range = range(at, at + word.len());
                Finding {
                    range,
                    run: range,
                    code: CheckCode("known-typo"),
                    fixes: Vec::new(),
                }
            })
            .collect(),
    );
    shown
}

/// `old`, where `text` first writes it, replaced by `new`: the text after, and what is told at
/// once, or that nothing is.
fn after(text: &str, words: &[&str], old: &str, new: &str) -> String {
    let mut shown = shown(text, words);
    let at = text.find(old).expect("the text to replace");
    let mut edited = text.to_owned();
    shown.edit(text, range(at, at + old.len()), new);
    edited.replace_range(at..at + old.len(), new);
    let told = match shown.left() {
        Some(left) => format!(
            "[{}]",
            left.iter()
                .map(|finding| &edited[finding.range])
                .collect::<Vec<_>>()
                .join(", ")
        ),
        None => "nothing".to_owned(),
    };
    format!("{edited:?}: {told}\n")
}

#[test]
fn a_finding_whose_word_is_changed_goes_and_the_others_move() {
    let got = [
        // A fix applied, and typed a letter at a time: in the word, and against its end.
        after("a teh b recieve", &["teh", "recieve"], "teh", "the"),
        after("a teh b recieve", &["teh", "recieve"], "eh", "h"),
        after("correctl teh", &["correctl", "teh"], " ", "y "),
        after("a teh b", &["teh"], " ", " x"),
        // Taken out with the text around it.
        after("a teh b recieve", &["teh", "recieve"], "a teh b ", ""),
    ];
    expect![[r#"
        "a the b recieve": [recieve]
        "a th b recieve": [recieve]
        "correctly teh": [teh]
        "a xteh b": []
        "recieve": [recieve]
    "#]]
    .assert_eq(&got.concat());
}

#[test]
fn an_edit_that_changes_no_shown_word_tells_nothing() {
    let got = [
        after("a teh b", &["teh"], "b", "bc"),
        after("a teh b", &["teh"], "a", "the"),
        // A space and a full stop against the word leave it the word it was.
        after("teh", &["teh"], "", "a "),
        after("teh b", &["teh"], " b", ". b"),
        // A formatter's: the word is written again, somewhere in what it wrote.
        after(
            "a  teh b recieve",
            &["teh", "recieve"],
            "a  teh b",
            "a teh b",
        ),
    ];
    expect![[r#"
        "a teh bc": nothing
        "the teh b": nothing
        "a teh": nothing
        "teh. b": nothing
        "a teh b recieve": nothing
    "#]]
    .assert_eq(&got.concat());
}

/// Whatever the edits, what is left to show is at its word still: 2 000 texts, twelve edits each,
/// from a seed.
#[test]
fn what_is_left_is_where_its_word_is() {
    const INSERTED: &[&str] = &["", " ", "x", "teh", "ї", "\n", "😀 ", "the words ", "."];
    let mut seed: u64 = 0x5eed;
    let mut next = |below: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % below
    };
    let words = ["teh", "recieve", "їжка", "occured"];
    let mut told = 0;
    for _ in 0..2_000 {
        let mut text = "Do teh thing, recieve їжка 😀 and\nwhat occured.".to_owned();
        let mut shown = shown(&text, &words);
        for _ in 0..12 {
            let edges: Vec<usize> = (0..=text.len())
                .filter(|at| text.is_char_boundary(*at))
                .collect();
            let from = next(edges.len());
            let to = (from + next(5)).min(edges.len() - 1);
            let inserted = INSERTED[next(INSERTED.len())];
            shown.edit(&text, range(edges[from], edges[to]), inserted);
            text.replace_range(edges[from]..edges[to], inserted);
            for finding in &shown.findings {
                assert!(
                    words.contains(&&text[finding.range]),
                    "{text:?}: {finding:?}"
                );
                assert_eq!(finding.range, finding.run, "{text:?}");
            }
            told += usize::from(shown.left().is_some());
        }
    }
    assert!(told > 1_000, "only {told} edits reached a finding");
}
