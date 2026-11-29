//! A template written in a page: its comments, its code read by the code's rules from inside
//! the code, a directive's brackets, and its code in an attribute's value.

use expect_test::expect;

/// Each token of `text`, read as the page language's, with the language that found it.
fn shown(text: &str) -> String {
    let languages = crate::Languages::new([
        (
            "page",
            r##"
[markup]
entity = "&"
attributes = ["title"]
[[comment]]
open = "{#"
close = "#}"
[[embed]]
open = "{{"
close = "}}"
language = "code"
inside = true
[[embed]]
open = "@verbatim"
close = "@endverbatim"
language = "code"
skip = true
[[embed]]
open = "@"
word = true
args = "("
language = "code"
inside = true
"##,
        ),
        (
            "code",
            r#"
outside = { open = ["<?code"], close = "?>" }
[[string]]
open = "'"
escape = '\'
"#,
        ),
    ]);
    let mut out = Vec::new();
    languages.scan(text, 0, &mut out);
    out.sort_by_key(|token| token.range.start());
    out.iter()
        .map(|token| {
            format!(
                "{} {:?} {:?}",
                token.language, token.kind, &text[token.range]
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_templates_comments_code_and_directives_are_not_the_pages_words() {
    expect![[r#"
        0 Comment " A note "
        0 Prose "\n"
        1 String "Close it"
        0 String " now"
        0 Prose "Hello, "
        1 String "friend"
        0 Prose " and admin@example.com\n"
        1 String "a string"
        0 Prose "\n"
        0 Prose "\n""#]]
    .assert_eq(&shown(
        "{# A note #}\n<p title=\"{{ 'Close it' }} now\">Hello, {{ name ~ 'friend' }} and admin@example.com\n@if (user == 'a string')\n@verbatim {{ 'not read' }} @endverbatim\n",
    ));
}
