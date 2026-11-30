use expect_test::{Expect, expect};

use crate::{Rules, scan};

/// Each token `rules` find in `text`, in order, with its text.
fn check(rules: &str, text: &str, expect: Expect) {
    let rules = Rules::parse(rules).unwrap();
    let mut out = Vec::new();
    scan(text, &rules, &mut out);
    out.sort_by_key(|token| (token.range.start(), std::cmp::Reverse(token.range.end())));
    let shown: Vec<String> = out
        .iter()
        .map(|token| format!("{:?} {:?}", token.kind, &text[token.range]))
        .collect();
    expect.assert_eq(&shown.join("\n"));
}

const RUSTISH: &str = r##"
reserved = ["fn", "let", "move", "mut", "self", "struct", "enum", "static"]
[[comment]]
open = "///"
doc = true
not = ["////"]
[[comment]]
open = "//"
[[comment]]
open = "/*"
close = "*/"
nested = true
[[string]]
open = '"'
escape = '\'
prefixes = ["b"]
[[string]]
open = "r"
raw = "#"
quote = '"'
[[char]]
quote = "'"
escape = '\'
[declare]
after = ["fn", "struct", "enum", "let", "static", "macro_rules!"]
skip = ["mut"]
patterns = ["let"]
closure = "|"
[[declare.scope]]
after = "fn"
open = "("
mark = "named"
generics = true
[[declare.scope]]
after = "struct"
open = "{"
mark = "named"
[[declare.scope]]
after = "enum"
open = "{"
mark = "first"
[[skip]]
word = "cfg"
args = "("
[[test]]
marker = "#[test]"
"##;

#[test]
fn comments_strings_and_what_is_neither() {
    check(
        RUSTISH,
        r##"/// Docs.
//// Not docs.
/* outer /* inner */ still */
let a = "Hello\nworld";
let b = r#"raw "quoted" text"#;
let c = b"bytes";
let d = 'x'; let e = '\''; fn f<'a>(s: &'static str) {}
let g = "unterminated
"##,
        expect![[r#"
            Doc "/// Docs."
            Comment "//// Not docs."
            Comment "/* outer /* inner */ still */"
            Declaration "a"
            String "Hello"
            String "world"
            Declaration "b"
            String "raw \"quoted\" text"
            Declaration "c"
            String "bytes"
            Declaration "d"
            Declaration "e"
            Declaration "f"
            Declaration "s"
            Declaration "g"
            String "unterminated\n""#]],
    );
}

#[test]
fn names_are_declared_after_keywords_and_in_scopes() {
    check(
        RUSTISH,
        r#"fn greet<F: Fn(u32) -> u32>(mut person: &str, count: u32) -> String {
    let mut total = 0;
    let (a, b) = pair;
    if let Some(found) = maybe {}
    let Point { x, .. } = point;
    let last = items[0];
    items.iter().map(|item| item * 2).filter(move |mut kept, &other: u32| kept > 0);
    let mask = flags | MASK;
    let both = 1 | bits;
    let none = || 0;
}
struct Point { pub x: f64, y: f64 }
enum Shape { #[default] Circle, Square(u32), Rect { w: u32 } }
static mut COUNTER: u32 = 0;
macro_rules! shout { () => {} }
#[cfg(feature = "std")]
fn uses(self) { Foo::bar(x) }
"#,
        expect![[r#"
            Declaration "greet"
            Declaration "person"
            Declaration "count"
            Declaration "total"
            Declaration "last"
            Declaration "item"
            Declaration "kept"
            Declaration "mask"
            Declaration "both"
            Declaration "none"
            Declaration "Point"
            Declaration "x"
            Declaration "y"
            Declaration "Shape"
            Declaration "Circle"
            Declaration "Square"
            Declaration "Rect"
            Declaration "COUNTER"
            Declaration "shout"
            Skip "(feature = \"std\")"
            Declaration "uses""#]],
    );
}

#[test]
fn a_test_marker_marks_the_item_after_it() {
    check(
        RUSTISH,
        "#[test]\nfn checks() { let s = \"data\"; }\nfn after() {}\n",
        expect![[r##"
            Test "#[test]\nfn checks() { let s = \"data\"; }"
            Declaration "checks"
            Declaration "s"
            String "data"
            Declaration "after""##]],
    );
}

const PHPISH: &str = r##"
reserved = ["function", "class", "static", "public", "private", "case", "const", "use", "as", "list"]
variable = "$"
outside = { open = ["<?php", "<?="], close = "?>" }
[[comment]]
open = "/**"
close = "*/"
doc = true
[[comment]]
open = "/*"
close = "*/"
[[comment]]
open = "//"
ends = ["?>"]
[[comment]]
open = "#"
not = ["#["]
ends = ["?>"]
[[string]]
open = "'"
escape = '\'
[[string]]
open = '"'
escape = '\'
interpolate = ["$", "{$", "${"]
[[string]]
open = "`"
skip = true
[[heredoc]]
open = "<<<"
raw = "'"
escape = '\'
interpolate = ["$", "{$", "${"]
[declare]
after = ["function", "class", "enum", "namespace", "static"]
paths = ["namespace"]
assign = true
[[declare.scope]]
after = "function"
open = "("
mark = "variables"
[[declare.scope]]
after = "class"
open = "{"
mark = "variables"
[[declare.scope]]
after = "enum"
open = "{"
mark = "keywords"
keywords = ["case"]
[[declare.scope]]
after = "foreach"
open = "("
mark = "after"
word = "as"
[[declare.list]]
after = "const"
mark = "assigned"
[[declare.list]]
after = "use"
mark = "after"
word = "as"
[[skip]]
word = "require"
until = ";"
"##;

#[test]
fn php_outside_its_tags_is_not_read_and_inside_is() {
    check(
        PHPISH,
        r#"<p>Some html text</p>
<?php
namespace App\Models;
use Foo\Bar as Baz;
/** A docblock. */
class User { public $name; const A = 1, B = 2; }
enum Status { case Active; }
function greet(int $count, ...$rest) { $total = 0; $same == 1; $this->x = 2; }
foreach ($rows as $key => $row) {}
$s = "Hi $name, {$user->name} and \"quoted\"";
$t = 'it\'s';
require __DIR__ . '/vendor/autoload.php';
$u = `ls -la`;
echo <<<EOT
  Hello $who
  EOT;
echo Foo::class; # a comment ?> trailing <?= 'x' ?>
"#,
        expect![[r##"
            Declaration "App"
            Declaration "Models"
            Declaration "Baz"
            Doc "/** A docblock. */"
            Declaration "User"
            Declaration "name"
            Declaration "A"
            Declaration "B"
            Declaration "Status"
            Declaration "Active"
            Declaration "greet"
            Declaration "count"
            Declaration "rest"
            Declaration "total"
            Declaration "key"
            Declaration "row"
            Declaration "s"
            String "Hi "
            String ", "
            String " and "
            String "quoted"
            Declaration "t"
            String "it"
            String "s"
            Skip " __DIR__ . '/vendor/autoload.php'"
            Declaration "u"
            Skip "`ls -la`"
            String "  Hello "
            Comment "# a comment "
            String "x""##]],
    );
}

/// A region of one language read by another's rules, each token tagged with its language: a page's
/// script is the script's, and its text the page's.
#[test]
fn a_region_is_read_by_its_own_languages_rules() {
    let languages = crate::Languages::new([
        (
            "page",
            r#"
[markup]
entity = "&"
[[embed]]
open = "<script"
head = ">"
close = "</script"
language = "script"
nocase = true
"#,
        ),
        (
            "script",
            r#"
[[comment]]
open = "//"
[[string]]
open = '"'
escape = '\'
"#,
        ),
    ]);
    let text = "<p>Some &amp; text</p><SCRIPT type=\"x\">// a note\nlet s = \"</p>\";</SCRIPT><p>after</p>";
    let mut out = Vec::new();
    languages.scan(text, 0, &mut out);
    out.sort_by_key(|token| token.range.start());
    let shown: Vec<String> = out
        .iter()
        .map(|token| {
            format!(
                "{} {:?} {:?}",
                token.language, token.kind, &text[token.range]
            )
        })
        .collect();
    expect![[r#"
        0 Prose "Some "
        0 Prose " text"
        1 Comment "// a note"
        1 String "</p>"
        0 Prose "after""#]]
    .assert_eq(&shown.join("\n"));
}

mod cmake;
mod components;
mod css;
mod forms;
mod fsharp;
mod haskell;
mod heredocs;
mod kept;
mod labels;
mod names;
mod rst;
mod ruby;
mod script;
mod statements;
mod strings;
mod templates;
mod tex;
mod typed;
mod xml;
