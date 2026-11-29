//! A component: a page whose script is in the language its `lang` names, and whose code in braces,
//! Svelte's `{expr}`, ends at the brace that balances it, in its text and in a tag alike.

use expect_test::expect;

/// Each token of `text`, read as a component's, with the language that found it.
fn shown(text: &str) -> String {
    let languages = crate::Languages::new([
        (
            "component",
            r##"
[markup]
entity = "&"
attributes = ["title"]
[[embed]]
open = "<script"
head = ">"
close = "</script"
language = "script"
[[embed]]
open = "<script"
head = ">"
close = "</script"
language = "typed"
attribute = "lang"
values = ["ts"]
requires = true
[[embed]]
open = "{"
close = "}"
language = "script"
skip = true
"##,
        ),
        (
            "script",
            r#"
[[string]]
open = '"'
"#,
        ),
        (
            "typed",
            r#"
[[string]]
open = "'"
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

/// An embed of `requires` is asked first, though the rules list it after the plain one, and only
/// for a tag with its attribute: the script of `lang="ts"` is read by the typed rules, and a plain
/// one by the plain rules.
#[test]
fn a_script_is_read_in_the_language_its_lang_names() {
    expect![[r#"
        2 String "typed text"
        0 Prose "\n"
        1 String "plain text"
        0 Prose "\n"
        0 Prose "Hello there""#]]
    .assert_eq(&shown(
        r#"<script lang="ts">'typed text'</script>
<script>"plain text"</script>
<p>Hello there</p>"#,
    ));
}

/// `{fn({ a })}` ends at the brace that balances its first, and a tag's `{() => (open = !open)}`
/// holds a `>` that ends no tag.
#[test]
fn code_in_braces_ends_at_the_brace_that_balances_it() {
    expect![[r#"
        0 Prose "Hello "
        0 Prose " and welcome"
        0 Prose "\n"
        0 Prose "Toggle the menu""#]]
    .assert_eq(&shown(
        r#"<p>Hello {fn({ a: "x" })} and welcome</p>
<button onclick={() => (open = !open)} {disabled}>Toggle the menu</button>"#,
    ));
}
