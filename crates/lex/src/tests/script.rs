//! A script language's code: regular expressions, templates, JSX, and the names of parameters,
//! members and keys that no keyword names.

use expect_test::expect;

use super::check;

const SCRIPT: &str = r##"
reserved = ["const", "let", "function", "class", "return", "if", "new", "this", "delete", "for"]
identifier = "$"
jsx = true
regex = { after = ["return", "typeof"] }
[[comment]]
open = "//"
[[comment]]
open = "/*"
close = "*/"
[[string]]
open = '"'
escape = '\'
[[string]]
open = "`"
escape = '\'
interpolate = ["${"]
[declare]
after = ["function", "class", "const", "let", "type", "interface"]
patterns = ["const", "let"]
not_before = ["of", "in"]
skip = ["*", "#", "static", "get", "set", "async", "readonly"]
rest = "..."
arrow = "=>"
types = ["as", "|"]
[[declare.scope]]
after = "function"
open = "("
mark = "params"
[[declare.scope]]
after = "class"
open = "{"
mark = "members"
[[declare.scope]]
after = "interface"
open = "{"
mark = "members"
generics = true
[[declare.scope]]
after = "type"
open = "{"
mark = "members"
[[declare.list]]
after = "const"
mark = "first"
object = "keys"
[[skip]]
word = "import"
args = "("
string = true
until = ";"
line = true
[[skip]]
word = "from"
string = true
"##;

/// A `/` where a value begins opens a regular expression, read past with what it holds; after a
/// value it divides. A mark ends before a comment, `!// why`, and before a regular expression.
#[test]
fn a_slash_divides_after_a_value_and_opens_a_pattern_elsewhere() {
    check(
        SCRIPT,
        r#"const half = total / 2 / count;
const pattern = /"quoted" [/] text/gi;
const flag = !// a comment after a mark
  ready;
if (x) found=/{(/.test(y);
function check() { return /a"b/; }
const $state = 1, print$ = 2;
"#,
        expect![[r#"
            Declaration "half"
            Declaration "pattern"
            Declaration "flag"
            Comment "// a comment after a mark"
            Declaration "check"
            Declaration "$state"
            Declaration "print$""#]],
    );
}

/// A template's text is cut around its substitutions, and the code in one is read as code: its
/// strings, its templates and its parameters.
#[test]
fn a_template_reads_its_substitutions_as_code() {
    check(
        SCRIPT,
        r#"const line = `Dear ${title(person, "friend")} and ${items.map((item) => `one ${item} more`)} done`;"#,
        expect![[r#"
            Declaration "line"
            String "Dear "
            String "friend"
            String " and "
            Declaration "item"
            String "one "
            String " more"
            String " done""#]],
    );
}

/// JSX's text between tags is a reader's, cut around its character references and its code;
/// an attribute's string is too, and a comment between attributes is a comment.
#[test]
fn jsx_text_is_read_and_its_code_is_code() {
    check(
        SCRIPT,
        r#"const view = (
  <section title="A tooltip &amp; more">
    Visible text {count} words&nbsp;here
    <Segmented<Choice>
      // a comment with an apostrophe's quote
      onChange={(picked) => pick(picked)}
    />
    <>A fragment</>
  </section>
);
const less = a < b;
"#,
        expect![[r#"
            Declaration "view"
            String "A tooltip "
            String " more"
            String "\n    Visible text "
            String " words"
            String "here\n    "
            Comment "// a comment with an apostrophe's quote"
            Declaration "picked"
            String "\n    "
            String "A fragment"
            String "\n  "
            Declaration "less""#]],
    );
}

/// Parentheses are a function's parameters when an arrow follows them, or a body after a name,
/// and a call's arguments otherwise; a ternary's `(a) : b` is neither.
#[test]
fn parameters_are_known_by_what_follows_their_parentheses() {
    check(
        SCRIPT,
        r#"const sum = (first, second = 1, ...others) => first;
const twice = value => value * 2;
call(argument, (inner) => inner);
const pick = cond ? (chosen) : other;
function named(alpha, { beta }, gamma) {}
const typed = (amount): string => amount;
for (const item of items) {}
"#,
        expect![[r#"
            Declaration "sum"
            Declaration "first"
            Declaration "second"
            Declaration "others"
            Declaration "twice"
            Declaration "value"
            Declaration "inner"
            Declaration "pick"
            Declaration "named"
            Declaration "alpha"
            Declaration "gamma"
            Declaration "typed"
            Declaration "amount""#]],
    );
}

/// A class's members, by what follows their names, and the keys of an object a variable is
/// declared with; not the keys of one passed to a call, nor of one that is an expression's.
#[test]
fn members_and_keys_are_declared_by_what_follows_them() {
    check(
        SCRIPT,
        r#"class Counter {
  total = 0;
  #secret = 1;
  static instances
  get current() {}
  get(key) {}
  delete(entry) {}
  async *stream() {}
}
const config = { verbose: true, retries: 3, run() {}, shorthand };
const tones = { good: "green" } as const;
const picked = { first: 1 }[which];
configure({ ignored: true });
"#,
        expect![[r#"
            Declaration "Counter"
            Declaration "total"
            Declaration "secret"
            Declaration "instances"
            Declaration "current"
            Declaration "get"
            Declaration "key"
            Declaration "delete"
            Declaration "entry"
            Declaration "stream"
            Declaration "config"
            Declaration "verbose"
            Declaration "retries"
            Declaration "run"
            Declaration "tones"
            String "green"
            Declaration "picked""#]],
    );
}

/// An object type's members are declared wherever the type is: an interface's, after what a
/// type follows, in generics after a name, and after a parameter's `:`.
#[test]
fn an_object_types_members_are_declared() {
    check(
        SCRIPT,
        r#"interface Shape<T> { sides: number; area(scale: number): number; label?: string }
type Outcome = { ok: true } | { reason: string };
const asked = input as { identifier: string };
const read = useRead<{ collection: Item[] }>(key);
function draw(options: { width: number }) {}
"#,
        expect![[r#"
            Declaration "Shape"
            Declaration "sides"
            Declaration "area"
            Declaration "scale"
            Declaration "label"
            Declaration "Outcome"
            Declaration "ok"
            Declaration "reason"
            Declaration "asked"
            Declaration "identifier"
            Declaration "read"
            Declaration "collection"
            Declaration "draw"
            Declaration "options"
            Declaration "width""#]],
    );
}

/// A module's path is skipped where a skip rule names its string; `import.meta` is an object.
#[test]
fn a_module_path_is_skipped_and_an_object_named_like_a_keyword_is_not() {
    check(
        SCRIPT,
        r#"import { readFile } from "node:fs";
const page = import("./page.js");
const mode = import.meta.env.MODE === "test";
const loaded = import(`./${name}.json`);
"#,
        expect![[r#"
            Skip " { readFile } from \"node:fs\""
            Declaration "page"
            Skip "\"./page.js\""
            Declaration "mode"
            String "test"
            Declaration "loaded"
            String "./"
            String ".json""#]],
    );
}

/// GraphQL's non-null mark ends a field's type as a word does, and the next line's field is one.
#[test]
fn a_postfix_mark_ends_a_member_at_its_line() {
    check(
        r##"
[declare]
after = ["type"]
postfix = ["!"]
[[declare.scope]]
after = "type"
open = "{"
mark = "members"
"##,
        "type User {\n  id: ID!\n  friends: [User!]!\n  name: String\n}\n",
        expect![[r#"
            Declaration "User"
            Declaration "id"
            Declaration "friends"
            Declaration "name""#]],
    );
}
