//! A language's lexical rules, read from its `lex.toml`: what opens and closes its comments and
//! strings, what declares a name, and what is skipped. Data, so that a language is a file and not
//! code. Every field is optional; a file of none reads every word as code.
//!
//! ```toml
//! reserved = ["fn", "let", "mut"]       # words never declared
//! variable = "$"                         # a name after it is a variable: PHP's `$user`
//! specials = "\"'0"                      # after `variable`, a variable of one character, which
//!                                        # opens nothing: Ruby's `$"`, `$'`, `$0`
//! identifier = "$"                       # what a name holds besides letters, digits and `_`
//! endings = "?!"                         # what a name may end with, and not begin with nor hold:
//!                                        # Ruby's `empty?`, `merge!`, and not `!x` nor `a!=b`
//! quoted = "``"                         # a name written whole between two of these, its spaces
//!                                        # in it: F#'s ``parses a flag`` ()
//! directives = ["NOLINT", "SPDX-"]       # a comment whose text begins with one of these is a
//!                                        # tool's, and no prose: `// NOLINT(...)`
//! regex = { after = ["return"] }         # a `/` where a value begins opens a regular expression:
//!                                        # after a mark or one of these words, not after a value;
//!                                        # `lines = true`, one over lines too, Ruby's `/x` ones,
//!                                        # and one where a line begins
//! jsx = true                             # a `<Tag` where a value begins is JSX: its text is prose
//! strays = true                          # a closing bracket that closes no open one is a mark:
//!                                        # a shell's case pattern, `start)`
//! escape = '\'                           # in code, it and the character after it are one value,
//!                                        # which opens nothing: a shell's `\"`, `\'`, `\(`
//! outside = { open = ["<?php"], close = "?>", language = "html" }
//!                                        # text outside these is another language's, or none's;
//!                                        # `not = ["<?xml"]` names what looks like an open
//!
//! [[embed]]
//! open = "<script"                       # a region another language reads: from here,
//! head = ">"                             # past this, which ends its head,
//! close = "</script"                     # to this, found first whatever the region holds
//! language = "javascript"
//! nocase = true                          # `<SCRIPT>` too
//! attribute = "type"                     # read only when the tag has no such attribute, or its
//! values = ["module", "text/javascript"] # value is one of these: not `application/json`
//! [[embed]]
//! open = "{{"                            # a template's code in the text or in an attribute's
//! close = "}}"                           # value, `{{ $user->name }}`,
//! language = "php"
//! inside = true                          # read from inside the language's code, as if its own
//!                                        # open tag came first
//! [[embed]]
//! open = "@"                             # a directive, `@if ($admin)`: a word after the open,
//! word = true                            # where no word ends, and the code in its `args`
//! args = "("
//! language = "php"
//! inside = true
//! skip = true                            # a region read by no language: `@verbatim`
//! [[embed]]
//! open = "<script"
//! attribute = "lang"
//! values = ["ts"]
//! requires = true                        # only a tag whose `attribute` is one of `values`, and
//!                                        # asked before an embed that opens alike: a component's
//!                                        # `<script lang="ts">`, read as TypeScript
//!
//! A markup language's `[[comment]]` rules open comments in its text too: Twig's `{# #}`.
//!
//! [keys]                                 # a data format's keys, declared, and its values
//! marks = [":"]                          # what follows a key: `name: value`, `name = "value"`
//! spaced = true                          # the mark is followed by a space or a line's end
//! free = true                            # a bare key is any text up to its mark: `my key: x`
//! dotted = "."                           # a key's parts: `a.b.c = 1`
//! headers = [["[[", "]]"], ["[", "]"]]   # a line of keys in these: `[package]`
//! plain = true                           # a value written bare is a string, to its line's end
//! blocks = ["|", ">"]                    # a block's lines, indented past its key's
//! items = "-"                            # a sequence's item, `- value`, holds a key or a value
//! values = ["run", "script"]             # keys whose value is a value, held to known typos
//! values_open = ["{"]                    # only a value that opens with one of these: npm's
//!                                        # `"scripts": {`, and not a list of scripts
//! literals = ["true", "null"]            # bare values that are no text, and neither is a number
//! tags = ["!", "&"]                      # what opens a value's tag or anchor, read past
//!
//! [css]                                  # a stylesheet: its selectors' classes and ids declared
//! variables = ["$"]                      # what a variable is written with, `$brand: red;`
//! placeholders = true                    # `%name` in a selector is declared: SCSS's
//! mixins = ["mixin", "function"]         # at-rules whose name and parameters are declared
//! mixin_classes = true                   # a class with parameters is a mixin, LESS's `.a(@w)`
//! interpolations = ["#{"]                # a name that interpolates is no name, `.icon-#{$x}`
//!
//! [tex]                                  # TeX: text is prose, cut at commands, math, `%`
//! skip = ["label", "cite"]               # commands whose arguments are no text: keys, paths
//! first = ["href"]                       # commands whose first argument is none, the rest text
//! environments = ["verbatim", "align"]   # environments whose body is no text: code, math
//!
//! [rst]                                  # reStructuredText: a paragraph, a title, a comment
//!                                        # are text, a literal block, a doctest, a table not
//! prose = ["note", "seealso"]            # directives whose content is text
//! titled = ["note"]                      # and whose argument is: an admonition's title
//! options = ["caption", "alt"]           # a directive's options whose value is text
//!
//! [markup]                               # a markup language: text between tags is prose
//! entity = "&"                           # `&amp;` cuts the text; it is no part of a word
//! attributes = ["alt", "title"]          # whose quoted value is text a reader reads
//! skip = ["code", "pre"]                 # elements whose content is not the page's words
//! values = true                          # an element's text that is all it holds, with no space
//!                                        # in it, is a value: `<version>3.11.0</version>`
//! quoted = true                          # an attribute's value is text with its quotes
//! cased = true                           # an attribute's name is matched as written: XML's
//!                                        # `header` is no XAML `Header`
//! namespaces = true                      # and past its namespace's prefix: `xlink:title`
//! [[markup.when]]
//! tag = "meta"                           # `<meta name="description" content="...">`: the value
//! attribute = "content"                  # of `attribute` is text when one of `keys` has one of
//! keys = ["name", "property"]            # `values`
//! values = ["description"]
//!
//! [[comment]]
//! open = "///"
//! doc = true                             # a doc comment
//! word_start = true                      # it opens only where a word begins: a shell's `#`
//! continues = true                       # a doc the line comments right after it, line by
//!                                        # line, are part of, one doc: Haddock's `-- |`; at a
//!                                        # line's first column, both
//! joined = true                          # line comments one right below the other, at a line's
//!                                        # first column, are one
//! docs = ["func", "type"]                # a doc when it and the comments it runs with come
//!                                        # right before one of these: Go's
//! not = ["////"]                         # unless one of these starts here
//! [[comment]]
//! open = "/*"
//! close = "*/"                           # a block; without `close`, the comment ends its line
//! nested = true
//! [[comment]]
//! open = "--[["
//! close = "]]"
//! level = "="                            # as many of these between the open's last two
//!                                        # characters as the writer likes, and as many in the
//!                                        # close after its first: Lua's `--[==[ ... ]==]`
//! ends = ["?>"]                          # what else ends a line comment
//!
//! [[string]]
//! open = '"'                             # `close` is `open` unless given
//! escape = '\'                           # the content is cut around each escape
//! escapes = "\\'"                         # what may follow it to make one; any, unless given
//! prefixes = ["b"]                       # letters that may come right before `open`
//! interpolate = ["$", "{$", "\\("]      # `$name`, or code up to the bracket matching the one
//!                                        # it ends with: `{$user}`, `\(name)`; a lone `{` that
//!                                        # is doubled, `{{`, is the text's
//! doubled = true                         # its close written twice is one of its characters: `'it''s'`
//! unless = ["$", "'"]                    # its close and then one of these is an escape, and no
//!                                        # close: Nix's `''$`, `'''`
//! nest = true                            # the bracket `open` ends with nests in it, each closed
//!                                        # by one `close`: Ruby's `%r{\d{3}}`, `%(a (b))`
//! spec = ":"                             # in an interpolation, what follows this is a format's
//!                                        # spec, no code: `{count:>8}`
//! [[string]]
//! open = '"'
//! whole = true                           # one span, its quotes and escapes in it: `"a\nb"`
//! cut = false                            # one span between the quotes, its escapes in it
//! value = true                           # a value, held only to known typos: Zig's `\\` lines
//! commands = true                        # after an escaped backslash, its letters are a LaTeX
//!                                        # command's name, read past: `"\\emph{x}"`
//! repeats = true                         # its close's quote written more times after its open
//!                                        # closes it only as many times: Erlang's `""""`, which
//!                                        # holds a `"""`
//! doc = true                             # a doc, its fenced code read past: Erlang's
//!                                        # `-doc """ ... """`
//! [[string]]
//! open = "r"
//! raw = "#"                              # `r#"..."#`: as many after `close` as before `quote`
//! quote = '"'
//! [[string]]
//! open = "`"
//! skip = true                            # read past, and nothing in it checked
//! annotation = true                      # and no value either, between a keyword and its name:
//!                                        # F#'s `| [<Hidden>] Verbose`
//! suffixes = ["B"]                       # written right after its close, one of these makes it
//!                                        # no text, read past: F#'s byte string, `"GATTACA"B`
//! holds = '"'                            # the strings it holds are read past whole for its close:
//!                                        # `[<Obsolete("Use [<Separator>] instead")>]`
//! [[string]]
//! open = 'CACHE STRING "'
//! follows = ['resource "*"', "variable"] # only right after one of these on its line, its words
//!                                        # and its quoted labels, `"*"` any: HCL's block labels
//! declares = true                        # its text is a name declared: `variable "region" {`
//! keys = ["script", "*Phase", "pre*"]    # only assigned to one of these keys on its line,
//!                                        # `nmt.script = ''...''`; a `*` is the rest of a
//!                                        # camelCase name, `pre*` is `preBuild`, not `prefix`
//! spaced = true                          # a space in `open` is any run of spaces and line
//!                                        # breaks: a cache variable's doc on the line below
//! [[string]]
//! open = '"'
//! inside = ["message"]                   # only in the brackets right after one of these words,
//!                                        # CMake's `message(STATUS "Found it")`; elsewhere the
//!                                        # next rule of its `open` is, written after it
//!
//! [[heredoc]]
//! open = "<<<"                           # `<<<END` ... `END`
//! raw = "'"                              # `<<<'END'` is not interpolated
//! skip = true                            # its body is read past, and nothing in it checked
//! tight = true                           # its name right after `open`: `<<~EOS`, not `a << b`
//! capitalized = true                     # its name capitalized or quoted: `<<END`, not `<<item`
//! languages = { HTML = "html" }          # a body whose name, in any case, is one of these is
//!                                        # that language's, read by its rules, what interpolates
//!                                        # in it cut out: `<<<HTML`, `<<<'YAML'`
//!
//! [[char]]
//! quote = "'"                            # `'a'` is a character, `'a` a lifetime, and neither a string
//! escape = '\'
//! [[char]]
//! quote = "?"
//! prefix = true                          # where a value begins, `?a` and `?"` are characters
//!
//! [declare]
//! after = ["fn", "struct"]               # the next name after one of these is declared
//! skip = ["mut", "*"]                    # read past between the word and the name: `mut`, a
//!                                        # generator's `function*`
//! paths = ["namespace"]                  # every part of the name after one of these: `App\Models`
//! patterns = ["let"]                     # the name is a pattern's: not when `(`, `{`, `::` or
//!                                        # `!` follows it, `let Some(x)`
//! not_before = ["of", "in"]              # nor when one of these follows: `for (const x of xs)`
//! types = ["as", "|"]                    # what a type follows, so that a `{` right after one is
//!                                        # an object type, its members declared: `as { id: T }`;
//!                                        # so is a `{` in generics after a name, `Ref<{ id: T }>`,
//!                                        # and after a return type's `):`
//! rest = "..."                           # a parameter's name follows it: `...rest`
//! postfix = ["!"]                        # marks that end a type as a word does: `String!`
//! qualified = [".", "::"]                # marks after a keyword's name that make it a
//!                                        # qualifier's: the name after the last is declared,
//!                                        # `function M.greet`, `def self.run`
//! arrow = "=>"                           # a name right before it is a parameter, `x => x`, and so
//!                                        # are the names in the `(...)` before it, or before a body
//!                                        # when a name comes first: a method's `area(scale) {`
//! assign = true                          # a variable right before `=` is declared
//! forms = { ends = ".", open = "(" }    # a name right after a form's end, at no depth, and
//!                                        # right before `open` is a function's: Erlang's first
//!                                        # clause, `greet(Name) ->`, and not the next, after `;`
//! members = ["member"]                  # of `after`, whose name is declared only after an object
//!                                        # and a mark of `qualified`: F#'s `member this.Area`,
//!                                        # and not `static member Create`
//! named = "::"                          # what a name is followed by for `mark = "named"`: a
//!                                        # `:`, unless given, Haskell's `{ name :: String }`
//! closure = "|"                          # names between two of these where a value begins:
//!                                        # Rust's `|a, b|`, not the `|` of `a | b`
//! [declare.typed]                         # a name declared after its type, `char *name`, where
//!                                        # a type begins a statement or a parameter
//! pointers = ["*", "&"]                  # marks between a type and its name
//! paths = ["::", "."]                    # what joins a type's parts, `std::vector`
//! annotation = "@"                       # an annotation's, after which a type may begin
//! directive = "#"                        # a directive's, whose line ends at its newline
//! after = ["for", "catch"]               # words whose `(` opens declarations
//! before = ["in"]                        # words that end a name, `foreach (var item in items)`
//! keywords = ["void", "int"]             # the language's own types: a `(` right after one is a
//!                                        # pointer's, `void(*handler)(int)`, not a call's
//! classes = ["class", "struct"]          # tags whose `{` holds members, where `Widget(int size)`
//!                                        # is a constructor
//! templates = ["template"]               # words whose `<...>` lists type parameters
//! parameters = ["typename"]              # words a type parameter's name follows in one
//! operators = ["operator"]               # a word whose name runs to its `(`: `operator+=`
//! constructors = true                    # a constructor's name is declared, `Widget(int size)`
//! type_parameters = true                 # a declaration's type parameters are declared,
//!                                        # `class Box<T>`, `Collect<K>(`
//! unions = ["|"]                         # marks between types of one name, `catch (A | B error)`
//! bodies_end = true                      # a tag's body ends its declaration, and no name follows
//!                                        # it, as C's `struct point {} origin;`
//! capitalized = true                     # a type begins capitalized or with one of `keywords`:
//!                                        # `println message` is a call, Groovy's
//! suffixes = ["?"]                       # marks written against a type that it goes on past:
//!                                        # `int? count`, and not a ternary's spaced `?`
//!
//! [declare.statements]                  # names a statement opens with
//! ends = "lines"                         # a newline outside brackets ends a statement, unless
//!                                        # a `\` ends its line; "values": a newline after a word,
//!                                        # a value or a closing bracket, as Go's does
//! assign = ["="]                         # the names before one of these are declared, `a, b = 1`,
//!                                        # and again after it, `a = b = 0`
//! single = [":", "in"]                   # one name alone, before one of these: `count: int`,
//!                                        # `for item in items`
//! heads = ["for", "if"]                  # keywords after which the statement's names begin
//! nested = true                          # and inside brackets too: F#'s `let` in `task { }`
//! blocks = ["{"]                         # brackets inside which statements begin
//! begin = [":"]                          # marks after which a statement begins, in one a
//!                                        # keyword opens: `else: total = 0`
//! functions = true                       # a name alone and then `()` declares a function: a
//!                                        # shell's `greet() {`
//! defines = true                         # a name, its brackets and then an `assign` declare a
//!                                        # function, Julia's `area(r) = pi * r^2`, and a call
//!                                        # does not, `println(x)`
//! paths = true                           # each part of a dotted name is a name: Nix's
//!                                        # `programs.git.enable = true`
//! indexed = true                         # a name indexed is assigned: `emoji[key]=value`
//! separators = ["&&", "|"]               # marks that end a statement, as a `;` does
//! docs = ["def", "class"]                # a string alone, the first statement of a block a
//!                                        # statement opened by one of these holds, is a doc,
//!                                        # and so is a file's first
//! [declare.statements]                   # Haskell's, by its layout:
//! ends = "layout"                        # a line at a block's column begins a statement, one
//!                                        # indented further goes on with it, one less ends the
//!                                        # block; a block's column is its first word's after one
//!                                        # of `layout`
//! layout = ["where", "let", "of", "do"]
//! curried = true                         # every name before the `assign`, `f x y = ...`, and
//!                                        # none in brackets, capitalized or after a `@`
//! guards = ["|"]                         # the names wait past these for the `assign`
//! methods = ["instance", "class"]        # in a block a statement opened by one of these, an
//!                                        # equation names somebody's method: its parameters are
//!                                        # declared, and its name is not
//! signatures = ["class"]                 # and in a block of one of these, `name :: type` is the
//! sign = "::"                            # method's name
//!
//! [[declare.scope]]
//! after = "fn"                           # in the first `(` after this word, or this mark:
//!                                        # Ruby's lambda, `->(x)`
//! open = "("
//! mark = "named"                         # named: a name right before `:`; variables: every
//!                                        # variable; first: the first name of each item;
//!                                        # keywords: the name after one of `keywords`, words
//!                                        # or marks, `data Color = Red | Green`;
//!                                        # after: every variable after the word `word`;
//!                                        # params: the first name of each item, and none of an
//!                                        # item that opens with a bracket or a value;
//!                                        # members: a class's or an interface's, the first name
//!                                        # of each member, by `;`, a newline or a closed bracket,
//!                                        # when a mark or a `(` follows it, `size: number`;
//!                                        # keys: an object's, by `,` only, `{ verbose: true }`
//!                                        # names: the first name of each item, when one has a
//!                                        # type after it, `(a, b int)`, not `(int, error)`;
//!                                        # fields: the names a line opens with, when a type
//!                                        # follows them, `A, B int`, and a method's name,
//!                                        # `Read(p []byte)`; lines: the names each line opens
//!                                        # with, `const ( A = iota; B )`
//! again = true                           # every such bracket after the word, up to a body: a
//!                                        # receiver's, `func (r *T) Name(a int)`, whose name
//!                                        # right before the next bracket is declared
//! strings = true                         # a string at its names' depth is skipped: a tag
//! next = true                            # its bracket comes right after the word or never:
//!                                        # `var (`, and not `type F func(`
//! generics = true                        # a `(` inside `<...>` before it is not the one
//! cancel = ["=", "("]                    # what says the word named no scope: an `enum` type's
//!                                        # `enum Kind KINDS[2] = {`, which holds no constants
//! depth = 2                              # the names one bracket further in: the fields of
//!                                        # `Shape { Rect { width: u32 } }` (1 unless given)
//! unnamed = ["CMAKE_", "_"]              # a name beginning with one of these is not declared:
//!                                        # CMake's own variables, `set(CMAKE_CXX_STANDARD 17)`
//! [[declare.list]]
//! after = "const"                        # up to the next `;`, after this word or this mark:
//!                                        # Haskell's lambda, `\x y -> ...`
//! mark = "assigned"                      # assigned: a name right before `=`; after: the name
//!                                        # after the word `word`; first: the first name after
//!                                        # each `,`; words: every word but an option's, after a
//!                                        # mark, a shell's `local -a cur prev`
//! object = "keys"                        # an object assigned in it, `= { ... }`, and its mark
//! until = ":"                            # what ends it besides a `;`: a lambda's parameters
//! strings = true                         # a string in it is skipped: an import's path
//! ends = ["member", "with"]              # words that end it: a union's cases, before its members
//!
//! [[skip]]
//! word = "cfg"
//! args = "("                             # what the brackets after the word hold
//! [[skip]]
//! word = "require"
//! until = ";"                            # up to the character outside brackets, or the end, or
//!                                        # a comment
//! line = true                            # or the end of the line outside brackets
//! [[skip]]
//! word = "include"
//! after = "#"                            # only right after this: `#include`, not `include(x)`
//! [[skip]]
//! word = "*"                             # any word right after `after`, read as a word, and
//! after = "@"                            # what its `args` hold skipped: an annotation's,
//! args = "("                             # `@SuppressWarnings("unchecked")`
//! [[skip]]
//! word = "using"
//! not = ["(", "var "]                    # not before these: C#'s `using (var file = ...)`
//! [[skip]]
//! word = "from"
//! string = true                          # the string right after it, or right after its `args`
//!                                        # bracket: `from "./path"`, `require("./path")`; not
//!                                        # one that interpolates, which is code's
//!                                        # A word followed by `.` is an object's, and skips
//!                                        # nothing: `import.meta`.
//!
//! [[test]]
//! marker = "#[test]"                     # the item after it, to the end of its `{...}`, is test code
//! ```

mod parse;

use rustc_hash::FxHashMap;

/// A language's rules, ready to scan with.
#[derive(Debug, Default)]
pub struct Rules {
    pub(crate) reserved: Vec<Box<str>>,
    pub(crate) variable: Option<char>,
    /// After `variable`, the characters that make a variable of one: see `specials`.
    pub(crate) specials: Box<str>,
    /// The ASCII bytes a name holds, a bit each: letters, digits, `_`, and `identifier`'s.
    pub(crate) name_bytes: u128,
    /// What a name may end with: see `endings`.
    pub(crate) endings: Box<str>,
    /// What a tool's comment begins with: see `directives`.
    pub(crate) directives: Vec<Box<str>>,
    /// What a name written whole is quoted with: see `quoted`.
    pub(crate) quoted: Option<Box<str>>,
    /// Whether a `/` where a value begins opens a regular expression.
    pub(crate) regex: bool,
    /// Whether a regular expression may go on over lines.
    pub(crate) regex_lines: bool,
    pub(crate) jsx: bool,
    pub(crate) outside: Option<Outside>,
    /// Longest `open` first.
    pub(crate) comments: Vec<CommentRule>,
    /// Longest `open` first.
    pub(crate) strings: Vec<StringRule>,
    pub(crate) heredocs: Vec<HeredocRule>,
    pub(crate) chars: Vec<CharRule>,
    pub(crate) declare: Declare,
    pub(crate) skips: Vec<SkipRule>,
    /// A closing bracket that closes no open one is a mark: a shell's case pattern, `start)`.
    pub(crate) strays: bool,
    /// In code, this byte and the character after it are one value: see `escape`.
    pub(crate) escape: Option<u8>,
    /// The skip rule of any word, `word = "*"`, which its `after` names: an annotation's.
    pub(crate) any_skip: Option<usize>,
    pub(crate) tests: Vec<Box<str>>,
    pub(crate) embeds: Vec<Embed>,
    pub(crate) markup: Option<Markup>,
    pub(crate) tex: Option<Tex>,
    pub(crate) rst: Option<Rst>,
    pub(crate) css: Option<Css>,
    pub(crate) keys: Option<Keys>,
    /// What may start at each first byte ([`Starts`]): a byte that starts nothing, a letter or a
    /// space, is passed without asking any rule.
    pub(crate) first: Vec<u8>,
    /// The bytes a markup language's text stops at: `<`, its entity, and the first bytes of its
    /// comments and of its embeds that open with no `<`. Sorted.
    pub(crate) markup_stops: Vec<u8>,
    /// Those of them a template's code or comment may open with inside an attribute's value.
    pub(crate) value_stops: Vec<u8>,
    /// Each string's openers with its prefixes, `b"` and `br#"`, longest first: the opener, the
    /// rule, and the prefix's length.
    pub(crate) openers: Vec<(Box<str>, usize, usize)>,
    /// Every word of a string's `inside`: the scanner holds, for each bracket open, which of
    /// them came right before it.
    pub(crate) callers: Vec<Box<str>>,
    /// What each word the rules name is to them, looked up once a word.
    pub(crate) words: FxHashMap<Box<str>, Word>,
}

/// The bits of [`Rules::first`].
pub(crate) struct Starts;

impl Starts {
    pub(crate) const COMMENT: u8 = 1;
    pub(crate) const STRING: u8 = 2;
    pub(crate) const HEREDOC: u8 = 4;
    pub(crate) const CHAR: u8 = 8;
    pub(crate) const TEST: u8 = 16;
    pub(crate) const CLOSE: u8 = 32;
    pub(crate) const REGEX: u8 = 64;
    pub(crate) const JSX: u8 = 128;
}

/// What a word is to a language's rules.
#[derive(Debug, Default, Clone)]
pub(crate) struct Word {
    pub(crate) reserved: bool,
    /// Read past between a keyword and its name: `mut`.
    pub(crate) skip: bool,
    /// The next name is declared.
    pub(crate) after: bool,
    /// Every part of the name that follows is declared.
    pub(crate) path: bool,
    /// The name after it is a pattern's.
    pub(crate) pattern: bool,
    /// One of `members`: its name is declared only after an object, `member this.Area`.
    pub(crate) member: bool,
    /// A keyword written with a `!` after it: `macro_rules!`.
    pub(crate) bang: bool,
    pub(crate) scopes: Vec<usize>,
    pub(crate) lists: Vec<usize>,
    /// The skip rule it starts.
    pub(crate) skip_rule: Option<usize>,
    /// A value follows it, not an operator: `return /x/` is a regular expression.
    pub(crate) operator: bool,
    /// A pattern's name before it is not declared: `for (const x of xs)`.
    pub(crate) not_before: bool,
    /// A type follows it: `as`.
    pub(crate) type_start: bool,
    /// Its `(` opens declarations: `for`, `catch`.
    pub(crate) opens: bool,
    /// A name before it is declared: `item in items`.
    pub(crate) ends: bool,
    /// One of the language's own types: `void`.
    pub(crate) primitive: bool,
    /// A tag whose `{` holds a class's members.
    pub(crate) class: bool,
    /// Its `<...>` lists type parameters.
    pub(crate) template: bool,
    /// A type parameter's name follows it in a template's `<...>`.
    pub(crate) parameter: bool,
    /// An operator's name follows it, up to its `(`.
    pub(crate) operator_name: bool,
    /// A statement's names begin after it: `for`.
    pub(crate) head: bool,
    /// A statement it opens holds a block whose first string is a doc: `def`.
    pub(crate) documented: bool,
    /// One name alone before it is declared: `for item in`.
    pub(crate) single: bool,
}

#[derive(Debug)]
pub(crate) struct Outside {
    pub(crate) open: Vec<Box<str>>,
    pub(crate) close: Box<str>,
    /// The language the text outside is, if any reads it.
    pub(crate) language: Option<Box<str>>,
    /// What looks like an `open` and is not one: `<?xml` beside PHP's short `<?`.
    pub(crate) not: Vec<Box<str>>,
}

#[derive(Debug)]
pub(crate) struct Embed {
    pub(crate) open: Box<str>,
    pub(crate) head: Option<Box<str>>,
    pub(crate) close: Box<str>,
    pub(crate) language: Box<str>,
    pub(crate) nocase: bool,
    /// The attribute whose value, when the tag has it, must be one of `values`.
    pub(crate) attribute: Option<Box<str>>,
    pub(crate) values: Vec<Box<str>>,
    /// Read from inside the language's code, past its own open tag.
    pub(crate) inside: bool,
    /// A directive: a word after `open`, and the code its `args` bracket holds.
    pub(crate) word: bool,
    pub(crate) args: Option<char>,
    /// Read by no language: passed whole.
    pub(crate) skip: bool,
    /// Only a tag whose `attribute` holds one of `values`: see `requires`.
    pub(crate) requires: bool,
}

/// A data format's keys and values: see `scan/data.rs`.
#[derive(Debug, Default)]
pub(crate) struct Keys {
    pub(crate) marks: Vec<Box<str>>,
    pub(crate) spaced: bool,
    pub(crate) free: bool,
    pub(crate) dotted: Option<char>,
    pub(crate) headers: Vec<(Box<str>, Box<str>)>,
    pub(crate) plain: bool,
    pub(crate) blocks: Vec<Box<str>>,
    pub(crate) items: Option<Box<str>>,
    pub(crate) values: Vec<Box<str>>,
    pub(crate) values_open: Vec<Box<str>>,
    pub(crate) literals: Vec<Box<str>>,
    /// What opens a value's tag or anchor, read past: `!string`, `&defaults`.
    pub(crate) tags: Vec<u8>,
}

/// A stylesheet's: see `scan/css.rs`.
#[derive(Debug, Default)]
pub(crate) struct Css {
    pub(crate) variables: Vec<u8>,
    pub(crate) placeholders: bool,
    pub(crate) mixins: Vec<Box<str>>,
    pub(crate) mixin_classes: bool,
    pub(crate) interpolations: Vec<Box<str>>,
}

/// TeX's: see `scan/tex.rs`.
#[derive(Debug, Default)]
pub(crate) struct Tex {
    pub(crate) skip: Vec<Box<str>>,
    pub(crate) first: Vec<Box<str>>,
    pub(crate) environments: Vec<Box<str>>,
}

/// reStructuredText's: see `scan/rst.rs`.
#[derive(Debug, Default)]
pub(crate) struct Rst {
    pub(crate) prose: Vec<Box<str>>,
    pub(crate) titled: Vec<Box<str>>,
    pub(crate) options: Vec<Box<str>>,
}

#[derive(Debug, Default)]
pub(crate) struct Markup {
    pub(crate) entity: Option<char>,
    pub(crate) attributes: Vec<Box<str>>,
    pub(crate) skip: Vec<Box<str>>,
    pub(crate) when: Vec<When>,
    /// An element's text that is all it holds, one word, is a value: see `values`.
    pub(crate) values: bool,
    /// An attribute's value is read with its quotes: see `quoted`.
    pub(crate) quoted: bool,
    /// An attribute's name is matched as written: see `cased`.
    pub(crate) cased: bool,
    /// An attribute's name is matched past its namespace's prefix: see `namespaces`.
    pub(crate) namespaces: bool,
}

#[derive(Debug)]
pub(crate) struct When {
    pub(crate) tag: Box<str>,
    pub(crate) attribute: Box<str>,
    pub(crate) keys: Vec<Box<str>>,
    pub(crate) values: Vec<Box<str>>,
}

#[derive(Debug)]
pub(crate) struct CommentRule {
    pub(crate) open: Box<str>,
    pub(crate) close: Option<Box<str>>,
    pub(crate) nested: bool,
    pub(crate) doc: bool,
    /// A doc when the comments it runs with come right before one of these words: Go's.
    pub(crate) docs: Vec<Box<str>>,
    /// It opens only where a word begins: a shell's `#`, and not `${name#prefix}` nor `$#`.
    pub(crate) word_start: bool,
    /// A doc that the line comments right after it go on with: Haddock's `-- |`.
    pub(crate) continues: bool,
    /// Line comments of it, one right below the other, are one comment, as a grammar's node.
    pub(crate) joined: bool,
    pub(crate) not: Vec<Box<str>>,
    pub(crate) ends: Vec<Box<str>>,
    /// What may be repeated inside its open's last two characters and its close's first two: see
    /// `level`.
    pub(crate) level: Option<char>,
}

impl CommentRule {
    /// How long its open is at the start of `rest`, and the close that ends it there, if it opens
    /// there: with a `level`, `--[==[` is closed by `]==]`.
    pub(crate) fn opens(&self, rest: &str) -> Option<(usize, Option<std::borrow::Cow<'_, str>>)> {
        let Some(level) = self.level else {
            return rest
                .starts_with(&*self.open)
                .then(|| (self.open.len(), self.close.as_deref().map(Into::into)));
        };
        let last = self.open.chars().next_back()?;
        let head = &self.open[..self.open.len() - last.len_utf8()];
        let after = rest.strip_prefix(head)?;
        let repeats = after.chars().take_while(|c| *c == level).count();
        if !after[repeats * level.len_utf8()..].starts_with(last) {
            return None;
        }
        let close = self.close.as_deref()?;
        let first = close.chars().next()?;
        let mut levelled = String::with_capacity(close.len() + repeats * level.len_utf8());
        levelled.push(first);
        levelled.extend(std::iter::repeat_n(level, repeats));
        levelled.push_str(&close[first.len_utf8()..]);
        Some((
            head.len() + repeats * level.len_utf8() + last.len_utf8(),
            Some(levelled.into()),
        ))
    }
}

#[derive(Debug)]
pub(crate) struct StringRule {
    pub(crate) open: Box<str>,
    pub(crate) close: Box<str>,
    /// `r#"..."#`: the character repeated between `open` and `quote`, and after `close`.
    pub(crate) raw: Option<(char, char)>,
    pub(crate) escape: Option<char>,
    /// What may follow `escape` to make an escape; any character, when empty.
    pub(crate) escapes: Box<str>,
    pub(crate) prefixes: Vec<Box<str>>,
    pub(crate) interpolate: Vec<Interpolation>,
    pub(crate) skip: bool,
    /// One span, its quotes and its escapes in it.
    pub(crate) whole: bool,
    /// Cut around escapes and interpolations: not when `cut = false`.
    pub(crate) cut: bool,
    /// A value, not text.
    pub(crate) value: bool,
    /// A doc: see `doc`.
    pub(crate) doc: bool,
    /// Its quote written more times after its open closes it only as many: see `repeats`.
    pub(crate) repeats: bool,
    /// After an escaped backslash, a LaTeX command's name: see `commands`.
    pub(crate) commands: bool,
    /// Its close written twice is a character of it.
    pub(crate) doubled: bool,
    /// An annotation, read past and nothing to what declares: F#'s `[<Literal>]`.
    pub(crate) annotation: bool,
    /// The quote of the strings it holds, read past whole for its close: see `holds`.
    pub(crate) holds: Option<u8>,
    /// What written right after its close makes it no text: see `suffixes`.
    pub(crate) suffixes: Vec<Box<str>>,
    /// The bracket its `open` ends with, which nests in it: see `nest`.
    pub(crate) nests: Option<u8>,
    /// In an interpolation, what follows this at its depth is a format's spec, and no code:
    /// `{count:>8}`.
    pub(crate) spec: Option<char>,
    /// The words whose brackets it opens only in: see `inside`.
    pub(crate) inside: Vec<Box<str>>,
    /// A space in its open is any run of spaces and line breaks: see `spaced`.
    pub(crate) spaced: bool,
    /// The keys it opens only when assigned to: see `keys`.
    pub(crate) keys: Vec<Box<str>>,
    /// What its line holds before it, for it to open: see `follows`.
    pub(crate) follows: Vec<Box<str>>,
    /// Its text is a name declared: see `declares`.
    pub(crate) declares: bool,
    /// What after its close makes the close an escape: see `unless`.
    pub(crate) unless: Vec<Box<str>>,
    /// The bytes its content is searched for: what starts its close, its escape and its
    /// interpolations.
    pub(crate) stops: Vec<u8>,
}

impl StringRule {
    /// What its text is.
    pub(crate) fn kind(&self) -> crate::Kind {
        if self.declares {
            crate::Kind::Declaration
        } else if self.doc {
            crate::Kind::Doc
        } else if self.value {
            crate::Kind::Value
        } else {
            crate::Kind::String
        }
    }

    /// The bytes [`StringRule::stops`] holds, for these parts.
    pub(crate) fn stops_of(
        close: &str,
        escape: Option<char>,
        interpolate: &[Interpolation],
        nests: Option<u8>,
        holds: Option<u8>,
    ) -> Vec<u8> {
        let mut stops: Vec<u8> = close.bytes().take(1).chain(nests).chain(holds).collect();
        let mut first = |text: &str| stops.extend(text.bytes().take(1));
        if let Some(escape) = escape {
            first(escape.encode_utf8(&mut [0; 4]));
        }
        for interpolation in interpolate {
            match interpolation {
                Interpolation::Variable(sign) => first(sign.encode_utf8(&mut [0; 4])),
                Interpolation::Block { open, .. } | Interpolation::Fixed(open) => first(open),
            }
        }
        stops.sort_unstable();
        stops.dedup();
        stops
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Interpolation {
    /// `$name`, `$user->name`, `$rows[0]`.
    Variable(char),
    /// Code up to the bracket that closes the one this ends with: `{$user->name}`, `${name}`,
    /// `\(name)`. The code starts after that bracket.
    Block {
        open: Box<str>,
        /// Where the code starts in `open`: after its bracket.
        code: usize,
        close: char,
    },
    /// These characters as written, read as a variable: a shell's `$@`, `$1`.
    Fixed(Box<str>),
}

#[derive(Debug)]
pub(crate) struct HeredocRule {
    pub(crate) open: Box<str>,
    /// The quote around the terminator that turns interpolation off: PHP's nowdoc `<<<'END'`.
    pub(crate) raw: Option<char>,
    pub(crate) escape: Option<char>,
    pub(crate) escapes: Box<str>,
    pub(crate) interpolate: Vec<Interpolation>,
    /// Its body is read past, and nothing in it checked: a shell script's or a Ruby test's.
    pub(crate) skip: bool,
    /// Its name is written right after `open`, with no space: Ruby's `<<~EOS`, not `class << self`.
    pub(crate) tight: bool,
    /// Its name begins with a capital letter, or a quote: `<<END`, not `items <<item`.
    pub(crate) capitalized: bool,
    /// The names that make its body another language's, each with that language: see `languages`.
    pub(crate) languages: Vec<(Box<str>, Box<str>)>,
}

#[derive(Debug)]
pub(crate) struct CharRule {
    pub(crate) quote: char,
    pub(crate) escape: Option<char>,
    /// The quote only comes before the character, where a value begins: Ruby's `?a`, `?"`.
    pub(crate) prefix: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Declare {
    pub(crate) after: Vec<Box<str>>,
    pub(crate) skip: Vec<Box<str>>,
    pub(crate) paths: Vec<Box<str>>,
    pub(crate) patterns: Vec<Box<str>>,
    pub(crate) not_before: Vec<Box<str>>,
    /// The marks of `skip`: `*`, `...`.
    pub(crate) skip_marks: Vec<Box<str>>,
    /// What a type follows: the marks of `types`, and whether any is listed.
    pub(crate) type_marks: Vec<Box<str>>,
    pub(crate) types: bool,
    pub(crate) assign: bool,
    pub(crate) closure: Option<char>,
    pub(crate) arrow: Option<Box<str>>,
    pub(crate) rest: Option<Box<str>>,
    /// Marks written after a type that end it as a word does: GraphQL's `String!`, after which a
    /// newline ends a member.
    pub(crate) postfix: Vec<Box<str>>,
    /// Marks after a keyword's name that make it a qualifier's: the name after the last is the
    /// keyword's, `function M.greet`, `def self.run`, `class Rack::Builder`.
    pub(crate) qualified: Vec<Box<str>>,
    /// What a name of `mark = "named"` is followed by: a `:` that is no `::`, unless given.
    pub(crate) named: Option<Box<str>>,
    /// Keywords of `after` whose name is declared only after an object: see `members`.
    pub(crate) members: Vec<Box<str>>,
    /// What ends a form, and the bracket after a function's name: see `forms`.
    pub(crate) forms: Option<(Box<str>, char)>,
    pub(crate) typed: Option<Typed>,
    pub(crate) statements: Option<Statements>,
    pub(crate) scopes: Vec<Scope>,
    /// The scopes a mark begins, `->(x)`, and no word: what a mark looks for, most often none.
    pub(crate) mark_scopes: Vec<usize>,
    pub(crate) lists: Vec<List>,
    /// The lists a mark begins, Haskell's lambda, `\x y -> ...`, and no word.
    pub(crate) mark_lists: Vec<usize>,
}

/// What a statement declares by its first names: see `declare/statement.rs`.
#[derive(Debug, Default)]
pub(crate) struct Statements {
    pub(crate) ends: Ends,
    pub(crate) assign: Vec<Box<str>>,
    pub(crate) single: Vec<Box<str>>,
    pub(crate) heads: Vec<Box<str>>,
    pub(crate) blocks: Vec<char>,
    pub(crate) begin: Vec<Box<str>>,
    pub(crate) docs: Vec<Box<str>>,
    pub(crate) functions: bool,
    /// A name and its brackets, and then an assign, declare a function: see `defines`.
    pub(crate) defines: bool,
    /// Each part of a dotted name is a name: see `paths`.
    pub(crate) paths: bool,
    pub(crate) indexed: bool,
    pub(crate) separators: Vec<Box<str>>,
    /// A keyword of `heads` begins a statement inside brackets too: F#'s `let` in `task { }`.
    pub(crate) nested: bool,
    /// The keywords after which a block of the layout begins: see `ends = "layout"`.
    pub(crate) layout: Vec<Box<str>>,
    /// Every name before the assign is declared: a function's and its parameters'.
    pub(crate) curried: bool,
    pub(crate) guards: Vec<Box<str>>,
    pub(crate) methods: Vec<Box<str>>,
    pub(crate) signatures: Vec<Box<str>>,
    pub(crate) sign: Option<Box<str>>,
}

/// Which newlines end a statement.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ends {
    /// None: only a `;` does.
    #[default]
    Semicolons,
    /// One outside brackets, unless a `\` ends its line: Python's.
    Lines,
    /// One after a word, a value, a closing bracket, `++` or `--`: Go's.
    Values,
    /// One that begins a line at its block's column, or left of it: Haskell's layout.
    Layout,
}

/// What a language declares after a type: see `declare/typed.rs`.
#[derive(Debug, Default)]
pub(crate) struct Typed {
    pub(crate) pointers: Vec<Box<str>>,
    pub(crate) paths: Vec<Box<str>>,
    pub(crate) annotation: Option<Box<str>>,
    pub(crate) directive: Option<Box<str>>,
    pub(crate) after: Vec<Box<str>>,
    pub(crate) before: Vec<Box<str>>,
    pub(crate) keywords: Vec<Box<str>>,
    pub(crate) classes: Vec<Box<str>>,
    pub(crate) templates: Vec<Box<str>>,
    pub(crate) parameters: Vec<Box<str>>,
    pub(crate) operators: Vec<Box<str>>,
    pub(crate) constructors: bool,
    pub(crate) type_parameters: bool,
    pub(crate) suffixes: Vec<Box<str>>,
    pub(crate) capitalized: bool,
    pub(crate) unions: Vec<Box<str>>,
    pub(crate) bodies_end: bool,
}

#[derive(Debug)]
pub(crate) struct Scope {
    pub(crate) after: Box<str>,
    pub(crate) open: char,
    pub(crate) mark: Mark,
    pub(crate) generics: bool,
    /// How many brackets in from the scope's own its names are: 1, or 2 for a variant's fields.
    pub(crate) depth: u32,
    /// Marks that cancel the scope while it waits for its bracket.
    pub(crate) cancel: Vec<Box<str>>,
    /// Every bracket of its kind after the word opens it, up to a body: Go's receiver,
    /// parameters and results, `func (r *T) Name(a int) (n int, err error)`; a name right before
    /// one, after the first, is declared.
    pub(crate) again: bool,
    /// A string at its names' depth is skipped: a struct's tags.
    pub(crate) strings: bool,
    /// Its bracket is the next thing after the word, or it is none: `var (`.
    pub(crate) next: bool,
    /// What a name it marks begins with that makes it no declaration: CMake's own variables,
    /// `set(CMAKE_CXX_STANDARD 17)`, a use of somebody else's.
    pub(crate) unnamed: Vec<Box<str>>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mark {
    /// A name right before `:`, not `::`: a parameter's, a field's.
    Named,
    /// Every variable.
    Variables,
    /// The first name of each item, after the bracket or a `,`: an enum's variants.
    First,
    /// The name after one of these words: an enum's `case`.
    Keywords(Vec<Box<str>>),
    /// Every variable after this word: `foreach ($rows as $key => $row)`.
    After(Box<str>),
    /// A name right before `=`, not `==` or `=>`: `const A = 1, B = 2`.
    Assigned,
    /// The first name of each item, and none of an item that opens with a bracket or a value:
    /// `(a, { b }, ...c)`.
    Params,
    /// The first name of each member when a mark or a `(` follows it, members ending at `;`, a
    /// newline or a closed bracket: a class's `size: number`, `area(scale) {}`.
    Members,
    /// The first name of each item when a mark or a `(` follows it, items ending at `,`: an
    /// object's `{ verbose: true, run() {} }`, and not `{ verbose }`.
    Keys,
    /// The first name of each item, when one of the items has a type after its name: Go's
    /// `(a, b int)`, and not `(int, error)` or `(io.Reader)`.
    Names,
    /// The names a line opens with, when a type follows them, `A, B int`, and not an embedded
    /// `io.Reader`; a method's name, `Read(p []byte)`, whose brackets on the line hold names.
    Fields,
    /// The names each line opens with: a group's, `const ( A = iota; B )`.
    Lines,
    /// Every word, but one right after a mark, an option's, `-a`: a shell's `local cur prev`.
    Words,
}

#[derive(Debug)]
pub(crate) struct List {
    pub(crate) after: Box<str>,
    pub(crate) mark: Mark,
    /// The mark of an object assigned in the list, `= { ... }`.
    pub(crate) object: Option<Mark>,
    /// The mark that ends it, besides a `;`.
    pub(crate) until: Option<Box<str>>,
    /// The words that end it: F#'s `member` after a union's cases.
    pub(crate) ends: Vec<Box<str>>,
    /// A string at its names' depth is skipped: an import's path.
    pub(crate) strings: bool,
}

#[derive(Debug)]
pub(crate) struct SkipRule {
    pub(crate) word: Box<str>,
    pub(crate) args: Option<char>,
    pub(crate) until: Option<char>,
    /// The end of a line outside brackets ends it too.
    pub(crate) line: bool,
    /// The string right after the word.
    pub(crate) string: bool,
    /// What must come right before the word: `#`.
    pub(crate) after: Option<Box<str>>,
    /// What the word must not come before.
    pub(crate) not: Vec<Box<str>>,
}

impl Rules {
    /// Every language the rules hand a region to: the text outside the code, an embed's, a named
    /// heredoc's body. A host's test holds each to one the lexer has rules for.
    pub fn regions(&self) -> Vec<&str> {
        let outside = self
            .outside
            .iter()
            .filter_map(|outside| outside.language.as_deref());
        let embeds = self.embeds.iter().map(|embed| &*embed.language);
        let heredocs = (self.heredocs.iter())
            .flat_map(|heredoc| heredoc.languages.iter().map(|(_, language)| &**language));
        outside.chain(embeds).chain(heredocs).collect()
    }

    /// Whether an ASCII `byte` is one a name holds.
    pub(crate) fn names(&self, byte: u8) -> bool {
        byte < 128 && self.name_bytes >> byte & 1 == 1
    }
}
