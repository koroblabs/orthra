//! A Blade template read whole: the page's text, a comment, the PHP of its echoes, blocks and
//! directives, and nothing of a directive's name.

use expect_test::expect;

use crate::Hosts;

#[test]
fn a_template_reads_its_page_its_comments_and_its_php() {
    let hosts = Hosts::builtin();
    let host = hosts
        .for_path("resources/views/welcome.blade.php")
        .expect("Blade has a host");
    assert_eq!(host.id(), "blade");
    let text = super::HOST.lex.sample;
    let mut spans = Vec::new();
    host.spans(text, &mut spans);
    let shown: Vec<String> = spans
        .iter()
        .map(|span| format!("{:?} {:?}", span.kind, &text[span.range]))
        .collect();
    expect![[r#"
        Comment "The page that welcomes a person back, which the author documents here."
        Value "layouts.app"
        Value "title"
        String "Welcome back to the dashboard"
        Value "content"
        String "A greeting for"
        Prose "Welcome back,"
        Prose "You manage"
        Prose "teams. Write to admin@example.com for help."
        Prose "—"
        String "Nothing to show here"
        Declaration "greeting"
        String "Hello there, friend"
        Declaration "farewell"
        String "Goodbye for now""#]]
    .assert_eq(&shown.join("\n"));
}
