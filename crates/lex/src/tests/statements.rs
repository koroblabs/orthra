//! A statement's first names, declared by the mark after them, where newlines end statements:
//! Python's and Go's. A docstring, an f-string's spec, names written before their types, and the
//! doc comment of what follows it.

use expect_test::expect;

use super::check;

pub(super) const PYTHON: &str = r##"
reserved = ["def", "class", "for", "in", "if", "else", "return", "lambda", "import", "as", "async"]
[[comment]]
open = "#"
[[string]]
open = '"""'
escape = '\'
cut = false
[[string]]
open = '"'
escape = '\'
cut = false
[[string]]
open = '"'
escape = '\'
cut = false
prefixes = ["f"]
interpolate = ["{"]
spec = ":"
[declare]
after = ["def", "class"]
skip = ["*", "**"]
[declare.statements]
ends = "lines"
assign = ["="]
single = [":", "in"]
heads = ["for", "async"]
begin = [":"]
docs = ["def", "class"]
[[declare.scope]]
after = "def"
open = "("
mark = "first"
[[declare.list]]
after = "lambda"
mark = "first"
until = ":"
[[declare.list]]
after = "import"
mark = "after"
word = "as"
"##;

pub(super) const GO: &str = r##"
reserved = ["func", "type", "struct", "interface", "var", "const", "if", "for", "switch", "return"]
[[comment]]
open = "//"
docs = ["func", "type", "var", "const"]
[[comment]]
open = "/*"
close = "*/"
docs = ["func", "type", "var", "const"]
[[string]]
open = '"'
escape = '\'
[[string]]
open = "`"
[declare]
after = ["func", "type", "var", "const"]
[declare.statements]
ends = "values"
assign = [":="]
heads = ["if", "for", "switch"]
blocks = ["{"]
begin = [":"]
[[declare.scope]]
after = "func"
open = "("
mark = "names"
again = true
[[declare.scope]]
after = "struct"
open = "{"
mark = "fields"
strings = true
[[declare.scope]]
after = "interface"
open = "{"
mark = "fields"
[[declare.scope]]
after = "const"
open = "("
mark = "lines"
next = true
"##;

#[test]
fn a_statement_declares_the_names_it_opens_with_by_the_mark_after_them() {
    check(
        PYTHON,
        r##"total = count = 0
first, self.second = pair
self.size = size = 1
ratio: float = 0.5
for item in items: label = item
for key, value in pairs: pass
found = needle in haystack
call(keyword=1, other=2)
total += 1
handler = lambda event, times=2: event
import numpy as np
result = first == second
"##,
        expect![[r##"
            Declaration "total"
            Declaration "count"
            Declaration "first"
            Declaration "size"
            Declaration "ratio"
            Declaration "item"
            Declaration "label"
            Declaration "found"
            Declaration "handler"
            Declaration "event"
            Declaration "times"
            Declaration "np"
            Declaration "result""##]],
    );
}

#[test]
fn a_string_alone_first_in_a_file_or_a_def_is_its_doc_and_elsewhere_a_string() {
    check(
        PYTHON,
        r##""""The module's doc."""
def area(self):
    # A comment first.
    """The area's doc."""
    note = "a string"
    "not first"
class Shape:
    """{} the shape's doc""".format(1)
"##,
        expect![[r##"
            Doc "The module's doc."
            Declaration "area"
            Declaration "self"
            Comment "# A comment first."
            Doc "The area's doc."
            Declaration "note"
            String "a string"
            String "not first"
            Declaration "Shape"
            String "{} the shape's doc""##]],
    );
}

#[test]
fn a_file_s_first_string_after_a_comment_is_no_doc() {
    check(
        PYTHON,
        "# A license.\n\"\"\"Not the module's doc.\"\"\"\n",
        expect![[r##"
            Comment "# A license."
            String "Not the module's doc.""##]],
    );
}

#[test]
fn an_f_string_is_cut_at_its_interpolations_and_not_at_a_format_s_spec() {
    check(
        PYTHON,
        r##"label = f"{name:#x} and {count:>{width}} items"
"##,
        expect![[r##"
            Declaration "label"
            String " and "
            String " items""##]],
    );
}

#[test]
fn go_declares_short_variables_typed_parameters_fields_and_groups() {
    check(
        GO,
        r##"type Shape struct {
	Sides, Corners int `json:"sides"`
	io.Reader
	Embedded
	Next *Shape
}
type Reader interface {
	Read(p []byte) (n int, err error)
}
const (
	First = iota
	Second
)
func (s *Shape) Area(scale, offset float64) (int, error) {
	if total, err := s.compute(); err != nil {
		return 0, err
	}
	callback := func(string, int) {}
	return total, nil
}
"##,
        expect![[r##"
            Declaration "Shape"
            Declaration "Sides"
            Declaration "Corners"
            Skip "`json:\"sides\"`"
            Declaration "Next"
            Declaration "Reader"
            Declaration "Read"
            Declaration "p"
            Declaration "n"
            Declaration "err"
            Declaration "First"
            Declaration "Second"
            Declaration "s"
            Declaration "Area"
            Declaration "scale"
            Declaration "offset"
            Declaration "total"
            Declaration "err"
            Declaration "callback""##]],
    );
}

#[test]
fn a_go_comment_is_a_doc_when_its_run_comes_right_before_a_declaration() {
    check(
        GO,
        r##"// Area is the area.
// Of a shape.
func Area() {}

// A note.

x := 1
"##,
        expect![[r##"
            Doc "// Area is the area."
            Doc "// Of a shape."
            Declaration "Area"
            Comment "// A note."
            Declaration "x""##]],
    );
}

pub(super) const SHELL: &str = r##"
strays = true
escape = '\'
reserved = ["if", "then", "fi", "case", "esac", "in", "while", "do", "done", "function", "for"]
variable = "$"
[[comment]]
open = "#"
not = ["#!"]
word_start = true
[[string]]
open = '"'
escape = '\'
cut = false
interpolate = ["$", "${", "$(", "$@", "$#", "$1"]
[[string]]
open = "'"
value = true
whole = true
[declare]
after = ["function", "for"]
[[declare.list]]
after = "local"
mark = "words"
[declare.statements]
ends = "values"
blocks = ["{"]
assign = ["=", "+="]
functions = true
indexed = true
separators = ["&&", "||", "|", ";;", ")"]
heads = ["then", "do", "while", "if"]
[[heredoc]]
open = "<<"
skip = true
"##;

#[test]
fn a_shell_script_declares_its_functions_locals_and_assignments() {
    check(
        SHELL,
        r##"#!/bin/sh
greet() {
  local -a person times
  emoji[smile]="happy face"
  list+=( more )
  test -f x && found=1
  echo "${#} args: ${name#prefix} $@ done" # a comment
  case "$1" in
    start) running=1 ;;
  esac
  cat <<EOF
qzxv body text
EOF
  while IFS= read -r line; do echo "$line"; done
}
"##,
        expect![[r##"
            Declaration "greet"
            Declaration "person"
            Declaration "times"
            Declaration "emoji"
            String "happy face"
            Declaration "list"
            Declaration "found"
            String " args: "
            String " "
            String " done"
            Comment "# a comment"
            Declaration "running"
            Declaration "IFS""##]],
    );
}

/// An escaped character opens nothing, `\'` in a parameter expansion and `\"` in a case pattern,
/// and a value's sign written against the `=`, `path=.git`, still assigns.
#[test]
fn a_shell_s_escaped_quotes_open_no_string() {
    check(
        SHELL,
        r##"case "$ch" in
  \"|\\|\$) quoted=1 ;;
esac
rest="${rest%%\'*}"
path=.git
count=-1
# after
"##,
        expect![[r##"
            Declaration "quoted"
            Declaration "rest"
            Declaration "path"
            Declaration "count"
            Comment "# after""##]],
    );
}
