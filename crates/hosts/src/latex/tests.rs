//! A LaTeX document read whole: its text and its comments, and none of its math, its code, nor
//! what a command names.

use expect_test::expect;

use crate::Hosts;

#[test]
fn a_document_reads_its_text_and_comments_and_not_its_math_or_keys() {
    let hosts = Hosts::builtin();
    let host = hosts.for_path("paper.tex").expect("LaTeX has a host");
    let text = super::HOST.lex.sample;
    let mut spans = Vec::new();
    host.spans(text, &mut spans);
    let shown: Vec<String> = spans
        .iter()
        .map(|span| format!("{:?} {:?}", span.kind, &text[span.range]))
        .collect();
    expect![[r#"
        Comment "The equations need it."
        Prose "A Sample Paper"
        Prose "Introduction"
        Prose "As"
        Prose "shows,"
        Prose ", and"
        Prose "this"
        Prose "holds; see Section"
        Prose "."
        Prose "'s work is cited in 50"
        Prose "of the papers,"
        Prose "one."
        Prose "The first point, with a"
        Prose "link to it"
        Prose "."
        Prose "Bold"
        Prose "words, and"
        Prose "A footnote's words."
        Prose "a note.""#]]
    .assert_eq(&shown.join("\n"));
}
