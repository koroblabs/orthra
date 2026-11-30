//! Erlang's and Julia's: a function named once, at its first clause, by what ends a form; a doc
//! in triple quotes, with as many quotes as it opens with; a character that holds a quote; a
//! binary read whole; a short function, `area(r) = ...`, and not a call; and Julia's `\\` command
//! read past.

use expect_test::expect;

use super::check;

pub(super) const ERLANG: &str = r##"
reserved = ["case", "end", "fun", "of", "when"]
[[comment]]
open = "%"
[[string]]
open = '-doc """'
close = '"""'
repeats = true
doc = true
[[string]]
open = "<<"
close = ">>"
holds = '"'
cut = false
value = true
[[string]]
open = '"'
escape = '\'
[[char]]
quote = "$"
escape = '\'
prefix = true
[declare]
forms = { ends = ".", open = "(" }
"##;

/// A function is declared at its first clause and not at the next, after a `;`; a call is not,
/// nor an attribute's name after its `-`; a doc opened with four quotes holds three.
#[test]
fn a_function_is_named_once_at_its_first_clause() {
    check(
        ERLANG,
        r##"-module(greet).
-doc """"
Says hello, as `""" text """` does.
"""".
greet([]) -> ok;
greet([H | T]) -> io:format(H), greet(T).
quote() -> $".
bin() -> <<"text/html", "a >> b">>.
"##,
        expect![[r##"
            Doc "\nSays hello, as `\"\"\" text \"\"\"` does.\n"
            Declaration "greet"
            Declaration "quote"
            Declaration "bin"
            Value "\"text/html\", \"a >> b\"""##]],
    );
}

pub(super) const JULIA: &str = r##"
reserved = ["end", "for", "function", "in"]
[[string]]
open = '"'
escape = '\'
interpolate = ["$"]
commands = true
[declare]
after = ["function"]
[declare.statements]
ends = "lines"
assign = ["="]
single = ["in"]
heads = ["for"]
defines = true
"##;

/// A short function declares its name, past a return type's `::`, and a call does not; a name
/// interpolated and then a bracket indexes nothing past the string's quote; a LaTeX command after
/// an escaped backslash is no text.
#[test]
fn a_short_function_is_declared_and_a_call_is_not() {
    check(
        JULIA,
        r##"area(r) = pi * r
width(s)::Int = 2
println(x)
s = "$name[:b"
t = "the \\emph{word} here"
"##,
        expect![[r#"
            Declaration "area"
            Declaration "width"
            Declaration "s"
            String "[:b"
            Declaration "t"
            String "the "
            String "{word} here""#]],
    );
}
