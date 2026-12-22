use orthra_hosts::{Span, SpanKind};
use orthra_packs::Packs;
use orthra_text::{TextRange, TextSize};

use super::RepeatedWord;
use crate::{Check, DocFacts, Strings};

/// The findings in `text`, its lines each a comment's span from `//` on, as the lexer gives them,
/// or all of it one span of prose.
fn found(text: &str, comments: bool) -> String {
    let (packs, _) = Packs::load(&["en-US"], None).unwrap();
    let span = |start: usize, end: usize, kind| Span {
        range: TextRange::new(TextSize::new(start as u32), TextSize::new(end as u32)),
        kind,
    };
    let mut spans = Vec::new();
    if comments {
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            if let Some(from) = line.find("//") {
                spans.push(span(
                    at + from,
                    at + line.trim_end().len(),
                    SpanKind::Comment,
                ));
            }
            at += line.len();
        }
    } else {
        spans.push(span(0, text.len(), SpanKind::Prose));
    }
    let facts = DocFacts {
        text,
        spans: &spans,
        words: &[],
        verdicts: &[],
        places: &[],
        listed: &[],
        strings: Strings::Text,
        packs: &packs,
    };
    let mut out = Vec::new();
    RepeatedWord.run(&facts, &mut out);
    let shown: Vec<String> = out
        .iter()
        .map(|finding| format!("{:?} -> {:?}", &text[finding.range], finding.fixes[0]))
        .collect();
    format!("{text:?}: [{}]\n", shown.join("; "))
}

#[test]
fn a_word_no_sentence_writes_twice_is_told() {
    let got = [
        "when the the type is set",
        "The the first",
        "(a a list), the name of of.",
        "one of the\nthe two",
        "the the the end",
    ]
    .map(|text| found(text, false));
    expect_test::expect![[r#"
        "when the the type is set": ["the the" -> "the"]
        "The the first": ["The the" -> "The"]
        "(a a list), the name of of.": ["a a" -> "a"; "of of" -> "of"]
        "one of the\nthe two": ["the\nthe" -> "the"]
        "the the the end": ["the the" -> "the"]
    "#]]
    .assert_eq(&got.concat());
}

#[test]
fn a_repeat_somebody_may_have_meant_is_not() {
    let got = [
        "what it is is a fact, and that that is",
        "a long long is very very long",
        "to   to",
        "plan A a day",
        "the The Hague",
        "the, the",
        "the the_name of the the-name in the the/path",
        "the\n\nthe",
        "ends with the\n- the next item",
        "ends with the\n-- the dash is a sentence's",
        "`for for` and `a\na b` then `the the",
    ]
    .map(|text| found(text, false));
    expect_test::expect![[r#"
        "what it is is a fact, and that that is": []
        "a long long is very very long": []
        "to   to": []
        "plan A a day": []
        "the The Hague": []
        "the, the": []
        "the the_name of the the-name in the the/path": []
        "the\n\nthe": []
        "ends with the\n- the next item": []
        "ends with the\n-- the dash is a sentence's": []
        "`for for` and `a\na b` then `the the": []
    "#]]
    .assert_eq(&got.concat());
}

#[test]
fn a_comment_goes_on_to_its_next_line_and_not_past_code() {
    let got = [
        "/// one of the\n/// the two\n",
        "// one of the\n//\n// the two\n",
        "/// what they are\n/// -- are they\n",
        "a(); // one of the\nb(); // the two\n",
        "    // set by\n    // by hand, or or not\n",
    ]
    .map(|text| found(text, true));
    expect_test::expect![[r#"
        "/// one of the\n/// the two\n": ["the\n/// the" -> "the\n///"]
        "// one of the\n//\n// the two\n": []
        "/// what they are\n/// -- are they\n": []
        "a(); // one of the\nb(); // the two\n": []
        "    // set by\n    // by hand, or or not\n": ["or or" -> "or"]
    "#]]
    .assert_eq(&got.concat());
}
