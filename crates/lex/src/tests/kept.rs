//! An incremental scan finds what a fresh scan of the same text finds, after every edit of a
//! sweep of seeded random edits, one at a time and several between two scans.

use lspkit_fuzz::Edits;

use super::{
    cmake::CMAKE,
    forms::{ERLANG, JULIA},
    fsharp::FSHARP,
    haskell::HASKELL,
    labels::NIX,
    ruby::RUBY,
    statements::{GO, PYTHON, SHELL},
};
use crate::{Kind, Languages, Lexed, Token};

/// What the edits are made of: what opens and closes a state, a string, a comment, a bracket, a
/// template's substitution, JSX, a regular expression, and what is no state at all.
const PALETTE: &[&str] = &[
    "{",
    "}",
    "(",
    ")",
    "[",
    "]",
    "\"",
    "'",
    "`",
    "${",
    "/*",
    "*/",
    "//",
    "\n",
    " ",
    ";",
    ",",
    "=>",
    "<p>",
    "</p>",
    "/",
    "x",
    "const ",
    "function ",
    "class ",
    ": ",
    "=",
    "<",
    ">",
    "?",
    "\"\"\"",
    "def ",
    "f\"{",
    ":=",
    "#",
    "\\\n",
    "\n    ",
    "func ",
    "var (",
];

const SCRIPT: &str = r##"
reserved = ["const", "let", "function", "class", "return", "if", "new", "this"]
identifier = "$"
jsx = true
regex = { after = ["return"] }
[[comment]]
open = "/**"
close = "*/"
doc = true
[[comment]]
open = "/*"
close = "*/"
[[comment]]
open = "//"
[[string]]
open = '"'
escape = '\'
[[string]]
open = "'"
escape = '\'
[[string]]
open = "`"
escape = '\'
interpolate = ["${"]
[declare]
after = ["function", "class", "const", "let"]
patterns = ["const", "let"]
skip = ["*", "#", "static", "get", "set", "async"]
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
[[declare.list]]
after = "const"
mark = "first"
object = "keys"
"##;

const C: &str = r##"
reserved = ["return", "if", "for", "sizeof"]
[[comment]]
open = "//"
[[comment]]
open = "/*"
close = "*/"
[[string]]
open = '"'
escape = '\'
[declare]
after = ["struct", "define"]
skip = ["static", "const", "typedef"]
[declare.typed]
pointers = ["*", "&"]
directive = "#"
after = ["for"]
keywords = ["void", "int", "char", "long"]
"##;

const PAGE: &str = r#"/** Greets the people who asked, in a few words. */
const greeting = "Hello, world", farewell = 'Goodbye for now';
const settings = { verbose: true, retries: 3, describe() { return "settings"; } };
function greet(person, title = "friend", ...others) {
  // A line comment that says why.
  return `Dear ${title} ${person.map((item) => `one ${item}`)} done`;
}
class Counter {
  total = 0;
  #secret = "hidden text";
  increment(amount) { return this.total + amount / 2; }
}
const view = (
  <section title="A tooltip for readers">
    Visible text {count} more words
  </section>
);
const pattern = /quick brown/g, ratio = total / parts;
"#;

const SOURCE: &str = r#"#include <stdio.h> /* printf */
#define CLAMP(value, low) ((value) < (low) ? (low) : (value))
typedef struct { int width; char *caption; } canvas_t;
static unsigned long total = 0, *cursor;
int measure(const struct canvas *surface, void (*visit)(int depth)) {
    for (int attempt = 0; attempt < 3; attempt++) { total += attempt; }
    printf("A message that %s says\n", "somebody");
    return sizeof total;
}
"#;

const YAML: &str = r##"
[[comment]]
open = "#"
[[string]]
open = '"'
escape = '\'
whole = true
[[string]]
open = "'"
whole = true
doubled = true
[keys]
marks = [":"]
spaced = true
free = true
plain = true
blocks = ["|", ">"]
items = "-"
values = ["run"]
literals = ["true", "false", "null"]
"##;

const WORKFLOW: &str = r##"# A workflow the author wrote.
name: Continuous integration
on: [push, pull_request]
my key: some value here  # a trailing comment
env:
  RUST_LOG: debug
  quoted: "Hello\nworld"
jobs:
  build:
    steps:
      - name: Check the code
        run: cargo test --all
          --release
      - run: |
          echo "first line"
          # still the block's
        shell: bash
    args:
      # mandatory
      -Dsonar.projectKey=x
    folded: >
      A folded paragraph
      over two lines.
list:
  - first item
  - { into: "#username", text: admin }
  - optional: true
"##;

const MODULE: &str = r##""""A module's doc."""
import os as system

class Shape:
    """A shape's doc."""
    sides: int = 0

    def area(self, scale=1, *args, **kwargs):
        # A comment first.
        """The area."""
        total = count = 0
        first, self.second = 1, 2
        for item in items:
            label = f"{item:>8} and {total}"
        if total: done = True
        values = [x for x in items]
        return lambda a, b=2: a + \
            b
"##;

const PACKAGE: &str = r##"
// Shape is a shape.
// It has sides.
type Shape struct {
	Sides, Corners int `json:"sides"`
	io.Reader
	Next *Shape
}

type Reader interface {
	Read(p []byte) (n int, err error)
}

const (
	First = iota
	Second
)

/* Area is its area. */
func (s *Shape) Area(scale, offset float64) (int, error) {
	if total, err := s.compute(); err != nil {
		return 0, err
	}
	for i := 0; i < 3; i++ {
		x := "text"
	}
retry:
	value := func(a int) int { return a }
	return value, nil
}
"##;

fn sorted(mut tokens: Vec<Token>) -> Vec<Token> {
    tokens.sort_by_key(|token| (token.range.start(), token.range.end(), token.kind as u8));
    tokens
}

/// What edits to a script with heredocs are made of besides: what opens and closes one, and the
/// states only a script has, a percent literal, an escape, a character, a closure's bar.
const HEREDOC_PALETTE: &[&str] = &[
    "<<~EOS", "<<EOF", "EOS\n", "EOF\n", "(", ")", "{", "}", "\"", "'", "#{", "%r{", "\\", "?",
    "|", "/", "$\"", "\n", " ", ",", "=", "#",
];

const SCRIPT_RB: &str = r##"# A script's comment.
attr_reader :first,
            :second
diff(<<~EOS, <<~TEXT)
  qzxv body
EOS
  more body
TEXT
add = ->(left, right) { left + right }
pattern = %r{\d{3}#{name}more}
loaded = $"
quote = ?"
TAIL = /
  \d+ "
/x
each { |*args, &block| args }
"##;

const SCRIPT_SH: &str = r##"#!/bin/sh
greet() {
  local -a person times
  path=.git
  case "$ch" in
    \"|\\) quoted=1 ;;
    start) running=1 ;;
  esac
  cat <<EOF | grep x
qzxv body text
EOF
  echo "${name#prefix} $@ done" # a comment
}
"##;

/// What edits to Haskell are made of: what moves a line's column, opens a block, begins or
/// joins a comment's run, and a statement's marks.
const LAYOUT_PALETTE: &[&str] = &[
    "\n", "  ", " ", "where ", "let ", "do", " of", "=", "|", "-- ", "-- | ", "\\", "@", "!", "(",
    ")", "{", "}", "\"", "'", "#if X\n", "x",
];

const MODULE_HS: &str = r##"-- | A module's doc
-- over two lines
module Main where

greet person n = "Hello"
  where helper y = y

classify value
  | value > 0 = "positive"
  | otherwise = "other"

instance Shape Int where
  area side = side

data Color = Red | Green { fieldOne :: Int }

main = do
  let quiet = 'q'
      nl = '\n'
  mapM (\item -> do
    let doubled = item
    pure doubled) items
"##;

/// What edits to F# are made of: a binding's keywords and marks, braces, an attribute, a quoted
/// name, a branch of the preprocessor.
const FSHARP_PALETTE: &[&str] = &[
    "\n", "    ", " ", "let ", "let! ", "member ", "fun ", "->", "=", ":", "|", "{", "}", "(", ")",
    "[<", ">]", "``", "\"", "#else\n", "#endif\n", "x",
];

const MODULE_FS: &str = r##"module M

type Shape =
    | Circle of float
    | [<Hidden>] Square
    member this.Area = 1

let rec factorial n : int = 1
let ``parses a flag`` () = List.map (fun item rest -> item)
let run = task { let! value = fetch (url :> obj) }
#if DEBUG
let shown = 1
#else
let secnd = 2
#endif
let alu = "GATTACA"B
"##;

/// What edits to CMake are made of: a command, its brackets, a quote and an escape, a bracket
/// comment's levels, the keywords a doc follows.
const CMAKE_PALETTE: &[&str] = &[
    "\n",
    " ",
    "message",
    "MESSAGE ",
    "option",
    "set",
    "(",
    ")",
    "\"",
    "\\",
    "#",
    "#[[",
    "]]",
    "=",
    "[",
    "]",
    "CACHE STRING ",
    "${",
    "}",
    "x",
];

const LISTS_CMAKE: &str = r##"cmake_minimum_required(VERSION 3.20)
#[==[ The project's
documentation ]==]
project(Demo DESCRIPTION "A demo")
option(USE_ZLIB "Use zlib" ON)
set(USE_PTHREADS ON CACHE STRING
    "Use the pthreads library.")
function(add_thing name sources)
  message(STATUS "Adding ${name}")
  MESSAGE (SEND_ERROR
    "${name}::target is wrong")
endfunction()
if(NAME STREQUAL "AppleClang")
  set(CMAKE_CXX_STANDARD 17)
endif()
"##;

/// What edits to Erlang, Julia and Nix are made of: what ends a form and a clause, a call's
/// brackets, an assign, triple quotes, a character's `$`, an indented string's quotes and a path's
/// dot.
const FORMS_PALETTE: &[&str] = &[
    "\n", " ", ".", ";", "(", ")", "=", "::", "\"", "\"\"\"", "$", "<<", ">>", "''", "''$", "-",
    "x", "greet", "{", "}",
];

const MODULE_ERL: &str = r##"-module(greet).
-doc """"
Says hello, as `""" text """` does.
"""".
greet([]) -> ok;
greet([H | T]) -> io:format(H), greet(T).
quote() -> $".
bin() -> <<"text/html", "a >> b">>.
other(X) -> X.
"##;

const SCRIPT_JL: &str = r##"area(r) = pi * r
width(s)::Int = 2
println(x)
s = "$name[:b"
for item in items
    total = item
end
t = "the \\emph{word} here"
"##;

const SET_NIX: &str = r##"{
  services.yubikey-agent.enable = true;
  buildPhase = ''make all'';
  prefix = ''some text'';
  doc = ''uses ''${name} here'';
  programs.git = { enable = true; };
}
"##;

/// PHP's: its code between open and close tags, a page outside them, a heredoc and a comment.
const PHP: &str = r##"
variable = "$"
outside = { open = ["<?php", "<?"], close = "?>", not = ["<?xml"] }
[[comment]]
open = "//"
[[comment]]
open = "/*"
close = "*/"
[[string]]
open = '"'
escape = '\'
interpolate = ["$", "{$"]
[[string]]
open = "'"
escape = '\'
[[heredoc]]
open = "<<<"
raw = "'"
interpolate = ["$", "{$"]
[declare]
after = ["function", "class"]
"##;

/// What edits to PHP are made of: its tags, a page's markup, a heredoc's name and quotes.
const PHP_PALETTE: &[&str] = &[
    "\n",
    " ",
    "<?php ",
    "?>",
    "<?",
    "<p>",
    "</p>",
    "<<<EOT\n",
    "EOT;\n",
    "\"",
    "'",
    "$",
    "//",
    "/*",
    "*/",
    "function ",
    "(",
    ")",
    "{",
    "}",
    "x",
];

const PAGE_PHP: &str = r##"<p>A page before the code.</p>
<?php
// A comment.
function greet($name) {
    $text = <<<EOT
    Hello, $name.
    EOT;
    return "Hi {$name}";
}
?>
<p>The page between.</p>
<?php
class Greeter {
    /* a block
       comment */
}
"##;

/// Seeded edits to `text`, scanned after every `every` of them, both ways.
fn sweep(rules: &'static str, text: &str, seed: u64, every: usize) {
    sweep_with(rules, text, seed, every, PALETTE);
}

/// [`sweep`], with edits made of `palette`.
fn sweep_with(rules: &'static str, text: &str, seed: u64, every: usize, palette: &[&str]) {
    let languages = Languages::new([("language", rules)]);
    let mut lexed = Lexed::default();
    let mut text = text.to_owned();
    let mut first = Vec::new();
    languages.scan_kept(&text, 0, &mut lexed, &mut first);
    assert!(
        first.iter().any(|token| token.kind == Kind::Declaration),
        "the rules read: {:?}",
        languages.rules(0).err()
    );
    let mut edits = Edits::new(seed, palette).span(3);
    let mut made = Vec::new();
    for round in 0..300 {
        let edit = edits.next(&text);
        lexed.edit(edit.range, edit.insert.len());
        edit.apply(&mut text);
        made.push(edit.to_string());
        if round % every != 0 {
            continue;
        }
        let mut kept = Vec::new();
        languages.scan_kept(&text, 0, &mut lexed, &mut kept);
        let mut fresh = Vec::new();
        languages.scan(&text, 0, &mut fresh);
        assert_eq!(sorted(kept), sorted(fresh),);
    }
}

#[test]
fn a_kept_scan_of_a_script_is_a_fresh_one_after_every_edit() {
    for seed in 1..=12 {
        sweep(SCRIPT, PAGE, seed, 1);
        sweep(SCRIPT, PAGE, seed + 100, 3);
    }
}

#[test]
fn a_kept_scan_of_yaml_is_a_fresh_one_after_every_edit() {
    for seed in 1..=12 {
        sweep(YAML, WORKFLOW, seed, 1);
        sweep(YAML, WORKFLOW, seed + 100, 3);
    }
}

#[test]
fn a_kept_scan_of_c_is_a_fresh_one_after_every_edit() {
    for seed in 1..=12 {
        sweep(C, SOURCE, seed, 1);
        sweep(C, SOURCE, seed + 100, 3);
    }
}

#[test]
fn a_kept_scan_of_python_is_a_fresh_one_after_every_edit() {
    for seed in 1..=12 {
        sweep(PYTHON, MODULE, seed, 1);
        sweep(PYTHON, MODULE, seed + 100, 3);
    }
}

#[test]
fn a_kept_scan_of_go_is_a_fresh_one_after_every_edit() {
    for seed in 1..=12 {
        sweep(GO, PACKAGE, seed, 1);
        sweep(GO, PACKAGE, seed + 100, 3);
    }
}

/// A letter typed in the middle of a word of each text: the scan after it meets the scan before it
/// past the edit, and reads no further, whatever the state at each line holds of the text after
/// it. A scan that never meets finds the same tokens, and costs a whole scan a keystroke.
#[test]
fn a_kept_scan_after_a_letter_meets_the_scan_before_it() {
    for (rules, text) in [
        (SCRIPT, PAGE),
        (C, SOURCE),
        (PYTHON, MODULE),
        (GO, PACKAGE),
        (YAML, WORKFLOW),
    ] {
        let languages = Languages::new([("language", rules)]);
        let mut lexed = Lexed::default();
        let mut tokens = Vec::new();
        languages.scan_kept(text, 0, &mut lexed, &mut tokens);
        // The first letter after the first third of the text, inside a word.
        let at = (text.len() / 3..text.len())
            .find(|&at| {
                text.as_bytes()[at].is_ascii_lowercase()
                    && text.as_bytes()[at - 1].is_ascii_lowercase()
            })
            .expect("a letter inside a word");
        let mut edited = text.to_owned();
        edited.insert(at, 'q');
        lexed.edit(
            orthra_text::TextRange::empty(orthra_text::TextSize::try_from(at).unwrap()),
            1,
        );
        let mut kept = Vec::new();
        languages.scan_kept(&edited, 0, &mut lexed, &mut kept);
        assert!(
            lexed.met(),
            "no meeting after a letter at {at} in:\n{edited}"
        );
    }
}

#[test]
fn a_kept_scan_of_ruby_is_a_fresh_one_after_every_edit() {
    for seed in 1..=12 {
        sweep_with(RUBY, SCRIPT_RB, seed, 1, HEREDOC_PALETTE);
        sweep_with(RUBY, SCRIPT_RB, seed + 100, 3, HEREDOC_PALETTE);
    }
}

#[test]
fn a_kept_scan_of_shell_is_a_fresh_one_after_every_edit() {
    for seed in 1..=12 {
        sweep_with(SHELL, SCRIPT_SH, seed, 1, HEREDOC_PALETTE);
        sweep_with(SHELL, SCRIPT_SH, seed + 100, 3, HEREDOC_PALETTE);
    }
}

#[test]
fn a_kept_scan_of_haskell_is_a_fresh_one_after_every_edit() {
    for seed in 1..=12 {
        sweep_with(HASKELL, MODULE_HS, seed, 1, LAYOUT_PALETTE);
        sweep_with(HASKELL, MODULE_HS, seed + 100, 3, LAYOUT_PALETTE);
    }
}

#[test]
fn a_kept_scan_of_fsharp_is_a_fresh_one_after_every_edit() {
    for seed in 1..=12 {
        sweep_with(FSHARP, MODULE_FS, seed, 1, FSHARP_PALETTE);
        sweep_with(FSHARP, MODULE_FS, seed + 100, 3, FSHARP_PALETTE);
    }
}

#[test]
fn a_kept_scan_of_cmake_is_a_fresh_one_after_every_edit() {
    for seed in 1..=12 {
        sweep_with(CMAKE, LISTS_CMAKE, seed, 1, CMAKE_PALETTE);
        sweep_with(CMAKE, LISTS_CMAKE, seed + 100, 3, CMAKE_PALETTE);
    }
}

#[test]
fn a_kept_scan_of_forms_and_short_functions_is_a_fresh_one_after_every_edit() {
    for seed in 1..=12 {
        sweep_with(ERLANG, MODULE_ERL, seed, 1, FORMS_PALETTE);
        sweep_with(ERLANG, MODULE_ERL, seed + 100, 3, FORMS_PALETTE);
        sweep_with(JULIA, SCRIPT_JL, seed + 200, 1, FORMS_PALETTE);
        sweep_with(JULIA, SCRIPT_JL, seed + 300, 3, FORMS_PALETTE);
        sweep_with(NIX, SET_NIX, seed + 400, 1, FORMS_PALETTE);
        sweep_with(NIX, SET_NIX, seed + 500, 3, FORMS_PALETTE);
    }
}

#[test]
fn a_kept_scan_of_php_and_the_page_around_it_is_a_fresh_one_after_every_edit() {
    for seed in 1..=12 {
        sweep_with(PHP, PAGE_PHP, seed, 1, PHP_PALETTE);
        sweep_with(PHP, PAGE_PHP, seed + 100, 3, PHP_PALETTE);
    }
}
