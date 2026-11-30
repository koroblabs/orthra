//! A heredoc whose name is a language's, `<<<HTML`, is read by that language's rules, what
//! interpolates in it cut out of its text; one named nothing else is a string.

use expect_test::expect;

/// Each token of `text`, read as the code language's, with the language that found it.
fn shown(text: &str) -> String {
    let languages = crate::Languages::new([
        (
            "code",
            r##"
outside = { open = ["<?code"], close = "?>", language = "page" }
[[comment]]
open = "//"
[[string]]
open = "'"
escape = '\'
[[heredoc]]
open = "<<<"
raw = "'"
escape = '\'
escapes = "$"
interpolate = ["$", "{$"]
[heredoc.languages]
PAGE = "page"
CODE = "code"
NOTHING = "unknown"
[declare]
after = ["function"]
"##,
        ),
        (
            "page",
            r##"
[markup]
entity = "&"
attributes = ["title"]
"##,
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

/// A page's body is the page's, in its name's any case, its text cut around what interpolates,
/// an attribute's value as well; a nowdoc's interpolates nothing.
#[test]
fn a_named_body_is_its_languages_and_what_interpolates_is_cut_out() {
    expect![[r#"
        1 Prose "Hello, "
        1 Prose " and welcome"
        1 Prose "\n"
        1 String "Our "
        1 String " page"
        1 Prose "\n"
        1 Prose "Costs $5 for {$all}"
        1 Prose "\n""#]]
    .assert_eq(&shown(
        "<?code $a = <<<Page\n<p>Hello, {$user->name} and welcome</p>\n<b title=\"Our $site page\"></b>\nPage;\n$b = <<<'PAGE'\n<p>Costs $5 for {$all}</p>\nPAGE;\n",
    ));
}

/// Code's own body is code from its first line, with or without its open tag; a name the rules
/// map to a language the lexer has no rules for, and one they do not name, are strings.
#[test]
fn code_is_code_and_other_names_are_strings() {
    expect![[r#"
        0 Declaration "greet"
        0 Comment "// a note"
        0 String "plain text"
        0 String "more text""#]]
    .assert_eq(&shown(
        "<?code $a = <<<'CODE'\nfunction greet() {} // a note\nCODE;\n$b = <<<NOTHING\nplain text\nNOTHING;\n$c = <<<EOT\nmore text\nEOT;\n",
    ));
}
