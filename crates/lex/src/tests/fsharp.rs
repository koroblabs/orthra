//! F#'s: `let` bindings, curried and typed, inside a computation expression's braces as well; a
//! member's name after its object only; a union's cases past their attributes, up to the members;
//! a lambda's parameters; a name written between double backticks; and what is read past.

use expect_test::expect;

use super::check;

pub(super) const FSHARP: &str = r##"
identifier = "'"
quoted = "``"
reserved = [
  "and", "fun", "inline", "let", "match", "member", "mutable", "of", "private", "rec", "static",
  "type", "use", "with",
]
[[comment]]
open = "//"
[[string]]
open = "[<"
close = ">]"
skip = true
annotation = true
holds = '"'
[[string]]
open = "#else"
close = "#endif"
skip = true
[[string]]
open = '"'
escape = '\'
whole = true
suffixes = ["B"]
[declare]
after = ["type", "let", "and", "member"]
skip = ["rec", "mutable", "inline", "static"]
qualified = ["."]
members = ["member"]
named = ":"
[[declare.scope]]
after = "let"
open = "("
mark = "named"
again = true
generics = true
cancel = ["="]
[[declare.list]]
after = "type"
mark = "keywords"
keywords = ["|"]
ends = ["member", "with"]
[[declare.list]]
after = "fun"
mark = "words"
until = "->"
[declare.statements]
ends = "layout"
heads = ["let", "and"]
nested = true
assign = ["="]
curried = true
guards = [":"]
"##;

/// A `let` declares its function and its curried and typed parameters, past a return type's
/// annotation and type parameters with a `,`; a `let!` inside braces; and not an access modifier's
/// function, nor a tuple's names, nor a `use`.
#[test]
fn a_let_declares_its_function_and_parameters() {
    check(
        FSHARP,
        r##"let rec factorial n : int = 1
let inline ignore<'ok, 'error> (tro: Task<'ok>) = tro
let run = task { let! value = fetch (url :> obj) }
let private hidden x = x
let first, second = pair
use stream = open path
"##,
        expect![[r#"
            Declaration "factorial"
            Declaration "n"
            Declaration "ignore"
            Declaration "tro"
            Declaration "run"
            Declaration "value"
            Declaration "first""#]],
    );
}

/// A member's name after its object, and not a static one's; a union's cases, an attribute between
/// a `|` and its case, up to the members; a lambda's parameters; a name between double backticks.
#[test]
fn members_cases_lambdas_and_quoted_names() {
    check(
        FSHARP,
        r##"type Shape =
    | Circle of float
    | [<Hidden; Description("a >] b")>] Square
    member this.Area = 1
    static member Create = 2
let ``parses a flag`` () = List.map (fun item rest -> item)
"##,
        expect![[r#"
            Declaration "Shape"
            Declaration "Circle"
            Skip "[<Hidden; Description(\"a >] b\")>]"
            Declaration "Square"
            Declaration "Area"
            Declaration "parses a flag``"
            Declaration "item"
            Declaration "rest""#]],
    );
}

/// The preprocessor's other branch is read past, and so is a byte string.
#[test]
fn the_other_branch_and_byte_strings_are_read_past() {
    check(
        FSHARP,
        r##"let alu = "GATTACA"B
#if DEBUG
let shown = 1
#else
let secnd = 2
#endif
"##,
        expect![[r##"
            Declaration "alu"
            Skip "\"GATTACA\"B"
            Declaration "shown"
            Skip "#else\nlet secnd = 2\n#endif""##]],
    );
}
