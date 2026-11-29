//! The forms a string takes in the rules: whole, uncut, a value, a doubled close, and
//! interpolations that close with another bracket.

use expect_test::expect;

use super::check;

/// A string read whole is one span with its quotes and escapes; one not cut is one span
/// between its quotes; a value is a value; a doubled close is one of its characters.
#[test]
fn a_string_is_read_whole_uncut_as_a_value_or_with_doubled_quotes() {
    check(
        r#"
[[string]]
open = '"'
escape = '\'
whole = true
[[string]]
open = "'"
doubled = true
[[string]]
open = "`"
escape = '\'
cut = false
value = true
"#,
        r#"a = "Hello\nworld"; b = 'it''s here'; c = `raw\ttext`;"#,
        expect![[r#"
            String "\"Hello\\nworld\""
            String "it''s here"
            Value "raw\\ttext""#]],
    );
}

/// An interpolation closes with the bracket it opens: `\(name)`; a lone `{` doubled is text.
#[test]
fn an_interpolation_closes_with_its_own_bracket() {
    check(
        r#"
[[string]]
open = '"'
escape = '\'
interpolate = ["\\("]
[[string]]
open = "'"
interpolate = ["{"]
"#,
        r#"a = "Hi \(person.name("x")) there"; b = 'Total {count} of {{braces}}';"#,
        expect![[r#"
            String "Hi "
            String "x"
            String " there"
            String "Total "
            String " of {{braces}}""#]],
    );
}
