//! CMake's: a quoted argument is text only in some commands' brackets (`inside`), and after a
//! keyword on the line below it as well (`spaced`); a bracket comment with as many `=` as the
//! writer likes (`level`); and a variable of CMake's own is no declaration (a scope's
//! `unnamed`).

use expect_test::expect;

use super::check;

pub(super) const CMAKE: &str = r##"
escape = '\'
[[comment]]
open = "#[["
close = "]]"
level = "="
[[comment]]
open = "#"
[[string]]
open = '"'
inside = ["message", "MESSAGE", "option"]
escape = '\'
cut = false
[[string]]
open = 'CACHE STRING "'
close = '"'
spaced = true
escape = '\'
cut = false
[[string]]
open = '"'
escape = '\'
skip = true
[[declare.scope]]
after = "function"
open = "("
mark = "words"
[[declare.scope]]
after = "set"
open = "("
mark = "first"
unnamed = ["CMAKE_", "_"]
"##;

/// A message's quoted arguments are text, in its brackets on the lines below too, its command
/// named in capitals or not; an option's doc is; a quoted argument anywhere else is read past.
#[test]
fn a_quoted_argument_is_text_in_some_commands_brackets() {
    check(
        CMAKE,
        r##"message(STATUS "Found it")
MESSAGE (SEND_ERROR
  "${ns}::name is wrong")
option(USE_ZLIB "Use zlib" ON)
if(NAME STREQUAL "AppleClang")
"##,
        expect![[r#"
            String "Found it"
            String "${ns}::name is wrong"
            String "Use zlib"
            Skip "\"AppleClang\"""#]],
    );
}

/// A cache variable's doc is text, on the line below its type as well; a variable is declared,
/// and not one of CMake's own nor a private one; a function's name and parameters are; an escaped
/// quote opens no string.
#[test]
fn cache_docs_and_declared_names() {
    check(
        CMAKE,
        r##"set(USE_PTHREADS ON CACHE STRING
    "Use the pthreads library.")
set(CMAKE_CXX_STANDARD 17)
set(_private 1)
function(add_thing name sources)
COMMAND sh -c \"make || exit\"
"##,
        expect![[r#"
            Declaration "USE_PTHREADS"
            String "Use the pthreads library."
            Declaration "add_thing"
            Declaration "name"
            Declaration "sources""#]],
    );
}

/// A bracket comment closes with as many `=` as it opened with, and `#[` alone is a line comment.
#[test]
fn a_bracket_comment_closes_at_its_own_level() {
    check(
        CMAKE,
        r##"#[==[ a ]=] still ]==]
#[ line
#[[ plain ]]
"##,
        expect![[r##"
            Comment "#[==[ a ]=] still ]==]"
            Comment "#[ line"
            Comment "#[[ plain ]]""##]],
    );
}
