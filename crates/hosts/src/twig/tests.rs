//! A Twig template read whole: the page's text and attributes, a comment as documentation, the
//! code's strings and names, and a template's path skipped.

use expect_test::expect;

use crate::Hosts;

#[test]
fn a_template_reads_its_page_its_comments_and_its_codes_strings() {
    let hosts = Hosts::builtin();
    let host = hosts.for_path("card.html.twig").expect("Twig has a host");
    let text = super::HOST.lex.sample;
    let mut spans = Vec::new();
    host.spans(text, &mut spans);
    let shown: Vec<String> = spans
        .iter()
        .map(|span| format!("{:?} {:?}", span.kind, &text[span.range]))
        .collect();
    expect![[r#"
        DocComment "Theme override for a card that greets the person reading it."
        DocComment "Available variables:"
        DocComment "- title: The title of the card."
        Declaration "card_classes"
        Value "card"
        Value "card--wide"
        String "Some words of a class"
        Declaration "field"
        Declaration "name"
        Declaration "label"
        String "A field label"
        String "Close the card"
        String "now"
        Prose "Welcome back to the page,"
        Prose ". You have"
        Prose "new messages."
        Declaration "item"
        String "Nothing to show here"
        String "Hello"
        String ", and welcome""#]]
    .assert_eq(&shown.join("\n"));
}
