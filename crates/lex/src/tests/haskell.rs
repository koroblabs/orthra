//! Haskell's: statements by the layout, curried equations, the methods of an instance and a
//! class, a data type's constructors and fields, a lambda's parameters, and Haddock's line
//! comments, which go on over the lines below them.

use expect_test::expect;

use super::check;

pub(super) const HASKELL: &str = r##"
identifier = "'#"
reserved = [
  "case", "class", "data", "deriving", "do", "else", "if", "import", "in", "instance", "let",
  "module", "newtype", "of", "pattern", "then", "type", "where",
]
[[comment]]
open = "-- |"
doc = true
continues = true
[[comment]]
open = "--"
joined = true
not = ["-->"]
[[comment]]
open = "{-"
close = "-}"
nested = true
[[string]]
open = "#if"
close = "\n"
skip = true
[[string]]
open = "#else"
close = "#endif"
skip = true
[[string]]
open = '"'
escape = '\'
whole = true
[[char]]
quote = "'"
escape = '\'
[declare]
after = ["data", "newtype", "type", "class"]
named = "::"
[[declare.list]]
after = "data"
mark = "keywords"
keywords = ["=", "|"]
[[declare.list]]
after = "\\"
mark = "words"
until = "->"
[[declare.scope]]
after = "data"
open = "{"
mark = "named"
[declare.statements]
ends = "layout"
layout = ["where", "let", "of", "do"]
heads = ["where", "let"]
assign = ["="]
curried = true
guards = ["|"]
methods = ["instance", "class"]
signatures = ["class"]
sign = "::"
"##;

/// An equation declares its function and its parameters, and not a constructor's pattern, what
/// brackets hold, an as-pattern's name or a strict one's; guards on the lines below it go on
/// with it; and `where` and `let` open blocks, inside brackets as well.
#[test]
fn an_equation_declares_its_function_and_parameters() {
    check(
        HASKELL,
        r##"greet person n = "Hello"
  where helper y = y

go (Just x) all@(first:_) !acc Nothing GT.EQ = acc
(<+>) left right = left
classify value
  | value > 0 = "positive"
  | otherwise = "other"

main = do
  let quiet = 'q'
      nl = '\n'
  mapM (\item -> do
    let doubled = item
    pure doubled) items
  print quiet
"##,
        expect![[r#"
            Declaration "greet"
            Declaration "person"
            Declaration "n"
            String "\"Hello\""
            Declaration "helper"
            Declaration "y"
            Declaration "go"
            Declaration "left"
            Declaration "right"
            Declaration "classify"
            Declaration "value"
            String "\"positive\""
            String "\"other\""
            Declaration "main"
            Declaration "quiet"
            Declaration "nl"
            Declaration "item"
            Declaration "doubled""#]],
    );
}

/// In an instance's block an equation names somebody's method, and only its parameters are
/// declared; in a class's a signature names one; a data type's constructors come after its `=`
/// and each `|`, its fields before their `::`.
#[test]
fn methods_constructors_and_fields_are_declared_where_they_are_named() {
    check(
        HASKELL,
        r##"class Shape a where
  area :: a -> Int

instance Shape Int where
#if FOO
  area side = side

data Color = Red | Green { fieldOne :: Int, fieldTwo :: String }
total = 1
"##,
        expect![[r##"
            Declaration "Shape"
            Declaration "area"
            Skip "#if FOO\n"
            Declaration "side"
            Declaration "Color"
            Declaration "Red"
            Declaration "Green"
            Declaration "fieldOne"
            Declaration "fieldTwo"
            Declaration "total""##]],
    );
}

/// A Haddock line comment goes on over the comment lines right below it, and a run of line
/// comments at a line's first column is one comment; indented, each line is its own. A
/// character escaped at length is a character, and `\\` is an operator, no lambda's.
#[test]
fn line_comments_run_and_characters_escape() {
    check(
        HASKELL,
        r##"-- | A doc
-- over two lines
-- A plain comment
--   in a run
  -- indented
  -- each its own
escape c = c == '\x2070' || xs \\ ys
"##,
        expect![[r##"
            Doc "-- | A doc\n-- over two lines\n-- A plain comment\n--   in a run"
            Comment "-- indented"
            Comment "-- each its own"
            Declaration "escape"
            Declaration "c""##]],
    );
}
