# Architecture

This document covers how a document becomes findings, where the crate boundaries run, and why each
boundary sits where it does. Nothing here is built yet. Where a decision waits on a measurement, the
document says which measurement, and `03-roadmap.md` says when it is taken.

The rule everything is judged by is in `CLAUDE.md`: **fast, resource-cheap, and quiet**.

---

## 1. The pipeline

```
text ─► Host ─────────► Span { range, kind }        where does prose live in this file?
     ─► Segment ──────► Word { range, shape, script } what are the words?
     ─► Route ────────► Word + the packs for its script
     ─► Checks ───────► Finding { range, code, data }  what is wrong?
     ─► LSP ──────────► Diagnostic                     UTF-16 / UTF-8 positions, one place

on request (code action / resolve), for ONE finding:
        Finding ─► Suggest ─► [context re-rank] ─► Offer ─► CodeAction
```

Two properties of this shape matter more than any single stage.

- **Diagnostics and suggestions are different paths.** Suggesting is the expensive operation:
  Hunspell-style suggestion costs milliseconds per word, and a check costs microseconds. Diagnostics
  never suggest. A user who looks at one finding pays for one word. The diagnostic carries what the
  code action needs (`Finding::data`), so the action does not re-run the pipeline.
- **Every stage is a pure function of the one before it plus configuration.** That is what makes
  `incremental == from-scratch` checkable at each stage rather than only at the end (`02-testing.md`
  level 1).

---

## 2. The crate graph

Dependencies point downward. Nothing reaches back up, and the matrix is a test
(`crates/tools/arch/src/dependency_rules.rs`).

```
orthra-cli        check / explain / dict build / pack install / perf / compare
orthra-lsp        protocol only: transport, documents, versions, cancellation, scheduling
orthra-project    a project's files, manifests, declarations and config; what the CLI and the
                  server both set their engine up from, so `orthra check` reports what the editor would
orthra-engine     document -> findings, finding -> offers; the ONLY API the server sees
orthra-checks     the Check registry; one directory per check
orthra-suggest    candidates for one word, ranked
orthra-context    the Scorer and Rewriter contracts, the sentence   (no runtime)
orthra-ml-local   in-process model runtime                          (feature, leaf)
orthra-ml-http    OpenAI-compatible localhost client                (feature, leaf)
orthra-lexicon    interning, verdict cache, project lexicon
orthra-dict       Dictionary trait; spellbook / fst live here and only here
orthra-segment    spans -> words
orthra-hosts      file -> spans; tree-sitter lives here and only here
orthra-packs      natural-language packs: data loading, script routing
orthra-text       TextRange, LineIndex, Script, LangTag, ids — nothing else
orthra-testkit  orthra-harness
```

`orthra-engine` plays the role `phrost-view` plays in phrost. The server cannot reach a host, a
dictionary or a cache directly; it asks the engine and gets DTOs back. That keeps protocol code free
of spelling semantics, and the inverse holds too: no crate below `orthra-lsp` names an LSP type.

The model runtimes are **leaves behind features**. A build without `ml-local` and `ml-http` is the
complete lexical server. The default build has both, because neither runs unless the editor's
settings ask for it. `ml-local` is 2.8 MB of a 27 MB binary. `ml-http` adds no dependency, because
ureq is in the binary already for installing packs. The Zed extension may ship either build; that is
a distribution decision, made in Phase 5 from measured binary sizes.

---

## 3. The host seam — where prose lives

"Language" means two different things in this project, and conflating them is the first design bug a
spell checker makes. A **host** is a programming or markup language: Rust, Markdown, a git commit
message. A **pack** is a natural language: en-US, uk-UA. They are orthogonal: a Rust file contains
English and Ukrainian, and Ukrainian appears in Rust and in Markdown. So they get two separate
seams.

```rust
pub trait Host: Sync {
    /// LSP language ids this host answers for ("rust"; "markdown"; "git-commit").
    fn language_ids(&self) -> &'static [&'static str];

    /// Facts about the host's text, not behavior: escape syntax, format placeholders,
    /// comment decorations to strip (`///`, `//!`, ` * `, `#`), directive comments to skip
    /// (`// eslint-disable`, `# type: ignore`), identifier conventions.
    fn conventions(&self) -> &'static Conventions;

    /// Words this host makes legal everywhere it is used: `impl`, `usize`, `std`, `fn`.
    fn vocabulary(&self) -> &'static [&'static str];

    /// Per-document state, so a host can parse incrementally.
    fn open(&self, text: &str) -> Box<dyn HostDoc>;
}

pub trait HostDoc: Send {
    fn edit(&mut self, edit: &TextEdit, new_text: &str);
    fn spans(&self, out: &mut Vec<Span>);
}

pub struct Span { pub range: TextRange, pub kind: SpanKind }
pub enum SpanKind { Comment, DocComment, String, Declaration(DeclKind), Prose }
```

**A tree-sitter host is data.** It consists of a grammar, a `spell.scm` query, `Conventions` and a
vocabulary. One generic `TreeSitterHost` runs them all, using captures such as `@comment`,
`@comment.doc`, `@string`, `@decl.function`, `@decl.type`, `@decl.variable` and `@decl.field`.
Incremental parsing comes for free from tree-sitter's `InputEdit`.

**Hosts that are not tree-sitter** are a handful of hand-written ones:

- `PlainText`: the whole document is prose.
- `Markdown`: pulldown-cmark, measured against tree-sitter-md 0.5.4 on the zero corpus's Markdown
  (76 files, 26 383 lines; 2026-11-05) and kept. The two extract the same prose to within 0.1 %, the
  difference being tree-sitter-md reading link reference labels as text. pulldown-cmark does the
  whole job in 0.46 ms per 2 000 lines; tree-sitter-md's block parse alone takes 20 ms, and 54 ms
  with its inline grammar, and its one advantage, incremental reparsing, has nothing to win back
  from a full parse that cheap. Inline code is a value, held to known typos as between backticks in
  a comment.
- `GitCommit`: lines starting with `#` and trailers such as `Signed-off-by:` are skipped.
- `LineComments { marker }`: for simple config formats.

Which host handles a language id comes from a table, decided once. An unknown language id is not
checked. That is deterministic and quiet. The config can map a language id to an existing host
(`[hosts] nix = "line-comments:#"`).

**A tree-sitter host's captures** (`crates/hosts/src/tree_sitter_host.rs`):

- `@comment`, `@doc`, `@string` and `@declaration` are spans;
- `@value` is code that is not a declaration, held to known typos: YAML's `run:` and `script:`;
- `@skip` claims a range for nothing: TS module paths, PHP's `require` paths and shell commands;
- `@test` marks test code whose strings are data: Rust's `#[cfg(test)] mod` and `#[test] fn`.

A grammar can say that a string of one token is a value (`SpanKind::Value`): a name, a version or a
path, held to known typos like code. TOML's `"derive"` and `"source.ocaml"` are values, and its text
has spaces. **Measured for code on 2026-11-29 and taken** for Rust, Python, JavaScript, TypeScript,
Go, PHP, Swift, Elixir, Zig, F#, Erlang and Elm, as the hosts added since had it: the zero corpus
lost 190 of its 1 120 findings (phrost 390 unknown words to 278, ripgrep 106 to 76, composer 103 to
83, helix 307 to 283), all keys and names (`"endsession"`, `"dirsep"`, `"byline-noterm-nonumber"`),
and the typo sample lost no typo. A one-word label someone reads is still held to known typos. Dart
keeps it off: its grammar ends a piece of a string at a quote of the other kind, and `'say "hi"'`
would be two values. A piece between escapes or substitutions is never one token, whatever its own
text: `Hello` of `"Hello\nworld"`, `Welcome,` of `` `Welcome, ${name}` ``. That was wrong in every
host that had it, C, Java and Kotlin among them, whose queries capture strings in pieces.

Doc comments are Markdown, and their fenced examples are dropped. Their tags are the host's data
(`DocTags`): PHPDoc's `@author`, `@since` and `@see` lines are not prose, and the type after
`@param`, `@return` or `@var` is code, even when its brackets run over several lines
(`array{dev: int, ...}`). A host also has a `vocabulary.txt` beside its `spell.scm`: the words of
the language (`async`, `usize`, `serde`), accepted in its files. A file on a test path has its
strings left out the same way: a `tests/` or `test/` directory in any language, and beyond that
whatever the host names as data (`*_test.rs`, `*.spec.ts`, `testdata/`). A file a tool writes, such
as `package-lock.json`, is named by its host as generated, and no host claims it.

**Identifiers are checked only at declarations** (`Declaration(_)`). A use of `serde_json::from_str`
is not yours to fix. A typo that is declared once is reported once, not at every one of its fifty
uses.

**The acceptance test for this seam:** adding Go should take a new directory, `hosts/go/` (with
`spell.scm`, `conventions.rs` and fixtures), plus one line in the registry, one grammar dependency
and one line in the Zed extension's language list. Nothing under `segment/`, `checks/`, `suggest/`
or `engine/` should change.

### The second engine: a lexer reading rules as data

**Built 2026-11-29** (`crates/lex`, `lexical_host.rs`). A spell checker needs no syntax tree, only
where a file's comments and strings are, which names it declares and what it skips, and those are a
lexer's to find. Profiled, tree-sitter's parse and query were about 90 % of a cold check.
`orthra-lex` reads a language's `lex.toml` beside its `spell.scm` (comments, strings with their
escapes, raw forms and interpolations, heredocs, character literals, declarations by keyword, scope,
list, closure and assignment, skips, test items) and hands the same captures to the same sweep
(`sweep.rs`). Everything else about a language is still its tree-sitter host's.

**The lexer reads a language by default once it is measured** (`Lex::replaces`, 2026-11-29): on real
files its findings are tree-sitter's, or fewer where tree-sitter misreads. Rust, PHP, HTML,
JavaScript, TypeScript, TSX, C, C++, JSON, TOML, YAML, Python, Go, Lua, Protocol Buffers, Make,
Dockerfile, Java, C#, Swift, CSS, SCSS, LESS, shell, Ruby, Vue, Svelte, Haskell, F#, CMake and XML
are, and since 2026-11-30 every other language (below), and Twig, Blade and LaTeX have only the
lexer: on gson and javapoet 306 of 309 Java files give tree-sitter's spans, the rest two
constructors, on Newtonsoft.Json, AutoMapper, serilog and MediatR 1 246 of 1 472 C# files, the rest
names the lexer declares and tree-sitter does not, `out var x`, and an explicit interface member's,
`void IList.Insert(`, which is somebody else's; the findings are the same on every one, and on
Alamofire, swift-argument-parser, vapor and RxSwift. A stylesheet has a mode of its own (`[css]`,
`scan/css.rs`): an item of a block is a declaration unless a `{` comes before its `;`; a selector's
classes, ids, placeholders and the pieces of a name an interpolation cuts are declared, so are a
variable, a custom property, a mixin and its parameters; a property's name is held to known typos,
and a `content:` string is text. On bootstrap's CSS 147 of 151 files give tree-sitter's spans, and
the findings are the same on bootstrap (3 044) and less.js (64); SCSS and LESS differ where
tree-sitter's grammars recover from an error and lose the rest of a block. LaTeX has a mode too
(`[tex]`, `scan/tex.rs`): its text is prose, a command's name and options are read past, a command
of `skip` with its arguments, `\label{key}`, math and an environment of code or math are no text,
and a comment is read by the same rules. A shell script's `#` opens a comment only where a word
begins, `${name#prefix}` and `$#` are none; a `\` escapes one character, `\"`, and opens nothing
(`escape`); a case pattern's `)` closes no bracket (`strays`); a heredoc's body is skipped; and a
command's assignments, `x=1`, `list+=(a)`, `path=.git`, after a separator or a keyword, `name() {`
and each name of `local`, `export` and `declare` are declared. On 1 288 scripts of oh-my-zsh, nvm,
Gentoo's system and Go's and Python's trees, 853 give tree-sitter's spans; where both engines read a
file whole the lexer reports what tree-sitter does or less, and on zsh, which tree-sitter-bash
cannot parse, it reads the comments the grammar's error recovery loses: 676 findings to 580, 132 the
lexer's alone, all of them in those comments, and 36 tree-sitter's alone, its error recovery reading
commands as text, or a word the lexer sees declared. A heredoc's body is read past at the end of the
line that opens it, whose rest is code, `expect_offense(<<~RUBY)`, and may open another, whose body
follows the first one's terminator. Ruby's percent literals nest their brackets, `%r{\d{3}}`
(`nest`); `$"` and `?"` hold no quote (`specials`, a `[[char]]` of `prefix`); a regular expression
may go on over lines, and begins where a line does (`regex.lines`); `?` and `!` only end a name
(`endings`); what follows `__END__` is data; and a lambda's parameters, `->(x)`, are a scope a mark
begins. On rubocop, sinatra and jekyll, 1 994 of 2 131 files give tree-sitter's spans and the
findings are the same on all three (38, 5 and 14); the rest are a destructured block parameter,
`|(k, v)|`, and a method's parameters without brackets, which tree-sitter declares and the lexer
does not yet, the strings in a heredoc's interpolations, which only tree-sitter reads, and `*rest`
in a multiple assignment, which only the lexer declares. A Vue or Svelte component is read by HTML's
rules and what it adds to them: its code in a template, `{{ ... }}` or `{expr}`, is read by no
language, Svelte's to the brace that balances it, in its text and in a tag, where
`onclick={() => (open = !open)}` holds a `>` that ends no tag; and its script and style are read by
their own languages' rules, TypeScript, SCSS or LESS when `lang` names one (an embed of `requires`).
tree-sitter's hosts read no script, and the lexer's are the findings a `.js` file's script would
have: on element-plus and vue-vben-admin (1 529 components) and SvelteKit and shadcn-svelte (3 230)
tree-sitter finds nothing the lexer does not, and the lexer 149 more, real typos among them,
`individal`, `expaned`, `vaild`, `reslove`, and a demo's names and data. Haskell's statements end by
its layout (`ends = "layout"`, `declare/layout.rs`): a block's statements begin at the column of the
first token after `where`, `let`, `of` or `do`, inside brackets as well, a line indented further
goes on, and one left of a block closes it; a comment's line and a preprocessor's are none to it. An
equation declares its function and every parameter before its `=` (`curried`), past guards, and none
in brackets, capitalized, strict, `!acc`, or named by an as-pattern; in an instance's block only the
parameters, the method being the class's, and in a class's a signature names one (`methods`,
`signatures`). A data type's constructors follow its `=` and each `|` (a list of keyword marks), its
fields come before their `::` (`named`), and a lambda's parameters after its `\` (a list a mark
begins). Haddock's `-- |` goes on over the comment lines right below it (`continues`), and a run of
line comments at the first column is one (`joined`), as tree-sitter-haskell makes them one node; the
preprocessor's other branch, `#else` to `#endif`, is read past. On pandoc, containers, xmonad and
aeson the findings are the same, 757, 188, 82 and 37, and 277 of 317 files give tree-sitter's spans.
F# reads the same way, its statements by `let` and `and` at any depth, a computation expression's
`let!` inside its braces (`nested`), a return type's `:` waiting for the `=` as a guard does, a
member's name after its object only, `member this.Area` (`members`), a union's cases after their `|`
up to the members (a list's `ends`), past an attribute, which is nothing to what declares and whose
strings are read whole (`annotation`, `holds`), a name between double backticks (`quoted`), and a
byte string, `"..."B`, read past (`suffixes`); and not a `use`, a tuple's names or a function an
access modifier names, which tree-sitter-fsharp's query does not reach. On Giraffe,
FsToolkit.ErrorHandling, Argu and Fantomas the findings are the same, 8, 34, 9 and 341; on Elmish
the lexer's are 22 to 23, a `#r` line's package left unread. A CMake quoted argument is text only in
the brackets of `message` and `option`, named in any case, on the lines below as well (a string of
`inside`, which the scanner holds by the word before each open bracket), and after `CACHE STRING`
and its kin, `COMMENT` and `DESCRIPTION`, a line break between them or not (`spaced`); elsewhere it
is a value. A bracket comment opens with as many `=` as the writer likes and closes with as many
(`level`, Lua's long comments too); a `\"` in an unquoted argument opens nothing; a function's name
and every parameter are declared, and a variable `set` or `option` names, but not CMake's own,
`CMAKE_CXX_STANDARD`, nor a private one (a scope's `unnamed`). On 2 700 files of CMake's modules,
its own tree, zlib and a system's installed packages the findings are tree-sitter's, 504 and 639,
line for line. XML is markup, as HTML is, and a word that is all its element holds,
`<version>3.11.0</version>`, is a value held to known typos (`values`); an attribute's value is read
with its quotes, by its name as written and past a namespace's prefix, `xlink:title` (`quoted`,
`cased`, `namespaces`); a CDATA section is read past to its `]]>`; a tag of `skip` is matched in any
case, so the names in a project file's `<Authors>` and `<Copyright>` are no findings, as they are in
tree-sitter's lowercase `<authors>` only. On 1 382 files of Android resources, Erlang's
documentation and test data, XLIFF, JATS, DocBook, .NET project files and property lists the lexer's
findings are 7 293 and tree-sitter's 7 314: the 23 those names, the one the lexer's alone a document
of two roots, whose second tree-sitter's error recovery loses. `--engine lex` reads every language
that has rules with the lexer, and `--engine tree-sitter` every language that has a grammar with
tree-sitter, for `orthra check`, `orthra perf`, `orthra explain` and `orthra spans <file>`, which
prints a file's spans to diff the engines. Every language now reads by the lexer, so a fixture of
the engine's dimensions runs through it alone (`tests/dimensions.rs`), and each language's sample is
read into spans (`lexical_host/tests.rs`). How the engines compared:

- **The same findings:** on every project of the zero corpus, and on every typo of the sample, the
  two engines report the same, line for line. 259 of orthra's 287 Rust files give the same spans to
  the byte; the rest differ where the lexer is the more complete, a closure's parameters inside a
  macro's arguments, which tree-sitter does not parse. 297 of composer's 309 PHP files do; the rest
  declare a variable assigned by reference, `$row = &$rows[0]`, which tree-sitter calls another
  expression.
- **Faster, cold and on a keystroke:** it reads 112 MB/s of helix's Rust and 147 MB/s of composer's
  PHP, by a table of what each first byte may start (a letter or a space asks no rule), its strings'
  openers made once, one lookup a word for what the rules make of it, and `memchr` to the end of a
  comment or to the next byte a string can stop at. Before those, 19 and 22 MB/s. A check per 2 000
  lines on the VM went from 16.8 to 3.6–3.7 ms on composer, 13.8 to 3.1–3.2 on ripgrep, 11.2 to 3.05
  on phrost and 5.9 to 2.25 on helix; a keystroke's p95, reading the document whole, from 0.91 to
  0.58 ms, 1.56 to 1.05, 1.07 to 0.58 and 1.19 to 0.73, below tree-sitter's reparse of what changed;
  RSS 1.5 to 1.8 MB less.
- **Languages inside languages** (built 2026-11-29): a language's rules may name regions another
  language reads, `[[embed]]` from an open through a head to a close found first whatever the region
  holds, as `</script>` closes a page's script, and `outside` with a language for what is outside
  its own tags. Every language's rules are one registry (`Languages`), each token carries its
  language, and each language's tokens are swept as that language's, its doc tags and its strings. A
  markup language has its own mode (`[markup]`): text between tags is prose, cut at entities; a tag
  is read for the attributes whose value is text; an element of `skip` is passed whole. HTML has
  rules: on a page of every kind it holds, and on the 48 pages of the projects beside orthra, the
  same spans as tree-sitter to the byte. A PHP file's page is read as HTML, which tree-sitter's PHP
  host leaves unread, and PHP's short open tag `<?` opens PHP where `<?xml` does not. A page's
  `<script>` and `<style>` are JavaScript's and CSS's, read once their rules are written, and a
  script of another type, `application/json`, is not. A heredoc whose name is a language's, PHP's
  `<<<HTML` or `<<<'YAML'`, in any case, is read by that language's rules, as an editor that injects
  the language highlights it (`[heredoc.languages]`, 2026-11-30), and what interpolates in it,
  `{$user->name}`, is cut out of its text; a body named `PHP` is code from its first line, with or
  without its `<?php`. Every language the rules name for a region is one the lexer has rules for
  (`lexical_host/tests.rs`): SQL and XML wait for theirs. On Symfony, Laravel, Twig and phpMyAdmin,
  whose tests hold 166 such YAML bodies, 81 JSON, 72 HTML, 41 PHP and 18 Lua, Laravel's queue
  scripts' Redis commands, `lpop` and `zcard`, are a Lua script's code and no longer 20 findings,
  Symfony's YAML has one real typo more, `metdata`, and phpMyAdmin's HTML two words of a page's
  text.
- **Script languages** (built 2026-11-29): a `/` where a value begins opens a regular expression,
  read past, and divides after a value; a template's substitutions, `${...}`, are read as code until
  their bracket closes, and its text resumes; JSX's text between tags is prose and its `{...}` code
  again. The names no keyword declares are known by what follows them: parentheses are a function's
  parameters when `=>` follows them, or a body after a name (a method's), and a call's arguments
  otherwise; a class's or an interface's member by the mark after its name; an object's keys only
  when the object is a variable's, and not when a type or an index follows it, `{ ... } as const`;
  an object type's members wherever a type is, after `:`, `as` or `|`, in generics after a name,
  after a return type's `):`. On the TypeScript of the three projects beside orthra, 892 of 893
  files give tree-sitter's spans to the byte; on 196 files of JavaScript in `node_modules`, 180 do,
  and the rest are minified bundles. The findings are the same, line for line, on all three projects
  and on the zero corpus. On foundry-ui's 759 files (122 315 lines, the VM), a check per 2 000 lines
  went from 18.7 to 4.6 ms, a keystroke's p95 from 0.67 to 0.44 ms, the slowest language to load
  from 38.8 to 1.1 ms, and RSS after the run from 19.9 to 16.8 MB.
- **A keystroke read again around the edit** (built 2026-11-29, `scan/kept.rs`): a document's scan
  keeps the scanner's state at the start of a line every kilobyte or so, and after edits resumes
  from the last point before them and reads until, past them, its state at a line is the old scan's
  at the same place, from where the old tokens and points are taken, moved with the text. Nothing
  after a line's start changes what was found before it, and a token the state held from before the
  meeting point stays where it is. Every fixture of the engine's dimensions runs through the lexer
  too, random edits included, and a sweep of seeded edits holds a kept scan to a fresh one, the two
  meeting about two scans in five. On foundry-ui a keystroke's p95 went from 0.44 to 0.27 ms,
  against tree-sitter's 0.67, and the slowest, in a 111 KB file, from 3.5 to 1.9 ms, against 2.47. A
  markup language, or one with regions another reads, is read whole.
- **Languages only the lexer reads** (built 2026-11-29): a host may be its rules alone
  (`LexicalGrammar`), with no grammar beside it, and then serves both engines. Twig and Blade are
  such hosts: a page read by HTML's rules, a template's comments, `{# #}` and `{{-- --}}`, and its
  code read by the code's rules from inside it, `{{ ... }}` as Twig's or as PHP's, and a Blade
  directive's brackets, `@foreach ($users as $user)`, as PHP's, its name no word of the page.
  tree-sitter's PHP read a Blade template's `<?php` alone, and nothing read a Twig template. On
  Drupal's core, 708 templates, they report 13 findings: words in their comments and text, a
  `RESTFul` among them.
- **Names after their type** (built 2026-11-29, `[declare.typed]`, `declare/typed.rs`): C's
  declarations name the type first, `size_t length`, `char *name`, `struct point *origin`, a
  function's parameters, a struct's fields, what a `typedef` names. A type begins where a
  declaration may, at a statement's or a parameter's start or after a modifier, and runs over its
  words, paths, generics, brackets and pointer marks; the word after it is a name when what follows
  ends a declarator, `=`, `;`, `,`, `:`, `(`, `[` or `)`, and a function's `(` is one only when it
  does not open with `*`, as a pointer's does, `void (*handler)(int)`. On 163 C files of the crates
  beside orthra (mimalloc, zstd, tree-sitter, blake3, ring, aws-lc, sqlite), 129 give tree-sitter's
  spans to the byte; the rest are tree-sitter's recovery from macros (`mi_decl_restrict void* f()`
  declares `mi_decl_restrict`), the strings and comments of a directive's line, which the lexer
  reads, and an `asm` block, which it skips. The findings are the same or fewer: zstd 285 to 270,
  blake3 13 to 9, ring 82 to 81, the instructions of `asm` blocks. C++ adds paths,
  `Cursor<A>::step`, whose `(` lists a definition's parameters, a template's parameters,
  `template <typename T>`, a class's body after a macro, `class EXPORT Widget {`, where
  `Widget(int size)` declares its parameters, `public:`, operators' parameters, a lambda's, and
  `extern "C"`. 21 of 32 C++ files give tree-sitter's spans; on aws-lc's 1 160 findings in C and
  C++, the lexer reports 1 153, the seven an `asm` block's. Java adds `.` paths, `Map.Entry<K, V>`,
  annotations, `@Override`, records' and constructors' names, and a lambda's parameters,
  `item -> item.name()`; C# a property, `string Name { get; set; }`, `int? count`,
  `foreach (var item in items)`, a declaration's type parameters, `Collect<K>(`, and a `using`
  statement's name. Their samples read alike; no Java or C# beyond them is on this machine.
- **Keys** (built 2026-11-29, `[keys]`, `scan/data.rs`): a data format's key is a word or a quoted
  string a mark follows, `name:` or `name =`, where a key may begin: a line's start, after a
  sequence item's `- `, after `{`, `[` or `,` in a flow. Each part of a dotted key is declared,
  `a.b.c = 1`, and of a table's header, `[tool.poetry]`; a YAML key may hold spaces, up to a mark a
  space follows. A YAML value written bare is a string to its line's end or a comment, and on over
  the lines indented past its key; a block's lines, `|` and `>`, are one; `true`, `null` and numbers
  are none. The value of a key the rules name, a CI step's `run:` or npm's `scripts`, is code, held
  to known typos. On the files of the zero corpus and of the projects beside orthra, 189 of 189 YAML
  files, 487 of 487 JSON files and 304 of 304 TOML files give tree-sitter's spans to the byte, and
  the findings are the same, line for line. A tag or an anchor before a value is read past,
  `!string |-`. A bare value reads the lines after it to know where it ends, so a point records how
  far its scan had looked, and a kept scan resumes only from a point whose scan had not looked at
  the edits. On starter workflows (the VM), a check per 2 000 lines went from 13.9 to 6.2 ms, a
  keystroke's p95 from 0.33 to 0.12 ms, and RSS after the run from 17.0 to 15.6 MB.
- **Statements** (built 2026-11-29, `[declare.statements]`, `declare/statement.rs`): a newline ends
  a statement where the rules say, outside brackets unless a `\` continues its line, as Python's
  does, or after a word, a value or a closing bracket, as Go's semicolons are inserted. The names a
  statement opens with are declared by the mark after them: `total = 0`, `a, self.b = pair`,
  `self.count = count = 0`, `count: int`, the one name of `for item in items`, and Go's
  `value, err := parse(text)`, in a block, after `if`, `for` and `switch` and after a case's `:`. A
  string alone first in a file, or in the block a `def` or a `class` opens, is its docstring, and a
  comment before a file's first string makes it none. An f-string's interpolations are code but for
  a format's spec, `{count:>8}`. Go's parameters are declared when one of them has a type after its
  name, `(a, b int)`, and not `(int, error)` (`declare/items.rs`); a struct's fields by the type
  after them, and not an embedded `io.Reader`; an interface's methods; a group's names,
  `const ( A = iota; B )`; a method's name after its receiver, `func (r *T) Name(`; an import's
  alias, its path skipped like a struct's tags. A Go doc comment is the comments right before
  `func`, `type`, `var`, `const` or `package`, whose code lines the doc's rules leave out. On 489
  Python files of the standard library and its packages, 481 give tree-sitter's spans to the byte;
  the rest are tree-sitter-python's reading of a raw string of escapes alone, `r'\\'`, which holds
  no word. On 487 Go files of the standard library, 394 do; in the rest the lexer is the more
  complete: a type switch's name, `switch x := v.(type)`, a type alias, `type T = U`, each name of
  `const a, b = 1, 2` and of a long parameter list, and a comment before a declaration inside a body
  read as its doc, as at the top level. Over all of Go's 6 049 files the lexer reports 8 findings
  fewer and 2 more, by the names it declares; over Python's 5 234 files, 1 fewer and 1 more, both
  tree-sitter-c reading the Python in Cython's `.c` files as declarations. On the VM, a check per 2
  000 lines went from 15.3 to 3.6 ms on Go's `net`, 15.4 to 4.0 on Python's `asyncio` and 20.2 to
  4.5 on meson; a keystroke's p95 from 1.34 to 0.91 ms, 1.73 to 1.13 and 2.14 to 1.37; a language's
  load from 3.7 to 1.8 ms for Go and 14.0 to 1.9 for Python.
- **Every language** (2026-11-30): the nineteen tree-sitter still read by default went to the lexer,
  each measured on a corpus of its own against tree-sitter, file by file, its findings tree-sitter's
  or fewer, or more where they are real: Kotlin, Dart, Elm, Objective-C, GraphQL and Nix give the
  same findings, line for line; Zig, Scala, PowerShell, INI, Groovy and SQL fewer; Erlang 974 to
  984, its function named once, at its first clause (a form's `forms`), its `-doc """` Markdown
  (`doc`, `repeats`, `""""` holding a `"""`), `$"` a character and a binary one value; Julia 1 598
  to 1 581, its docstrings, `"\\alpha"` and `\\emph` a LaTeX command (`commands`), `area(r) = ...` a
  function (`defines`), and `"$name[:b"` no index past its quote; OCaml 142 to 142, a `let` as F#'s;
  Nix 102 to 102, an attribute's path (`paths`), a name with `-`, a script assigned to `buildPhase`
  a value (`keys`) and `''$` an escape (`unless`); HCL a block's labels (`follows`, `declares`);
  reStructuredText, read by its own mode (`[rst]`, `scan/rst.rs`), 1 775 to 1 770, an admonition
  named in capitals and the sentence before a `::` read. Objective-C's method selectors, in an
  implementation too, found `Capcity` and `Memoty`; Groovy `tiple`, which tree-sitter-groovy lost.
  Cold, a check per 2 000 lines went from 10 to 82 ms to 2.6 to 7.3, a keystroke's p95 from as much
  as 7.1 ms to at most 0.41 (GraphQL's one 20 000-line schema aside, 2.5), and the slowest keystroke
  from as much as 110 ms (Julia) to 1.8.

---

## 4. The pack seam — natural languages

**A pack is a directory of data, not code:**

```
packs/uk-UA/
  pack.toml
  uk_UA.aff, uk_UA.dic      (or uk_UA.fst — see §7)
  typos.tsv                 optional: known misspelling <TAB> correction
  confusables.tsv           optional: real-word confusion sets, for the context tier
  LICENSE                   required — a pack without one does not load
```

```toml
tag = "uk-UA"
script = "Cyrl"
dictionary = { hunspell = "uk_UA" }
vocabulary = ["vocabulary.txt"]             # accepted whatever the case, beside the dictionary
rare-words = ["words.txt"]                  # accepted as rare words are, never offered (§7)
prefixes = ["пере", "недо"]                  # a prefix on an accepted word: a rare word (§7)
vocabulary-suffixes = []                    # an ending on a word only the vocabulary has (§7)
word-internal = ["'", "’", "ʼ", "-"]          # characters that do not end a word
normalize = { "'" = "ʼ", "’" = "ʼ" }          # checked in one form, reported in the original
name-labels = ["автор", "автори"]            # `# Автор: …` starts a comment line of names
```

A pack names its files relative to its own directory, and may name a neighbor's: en-GB's
`typos = "../en-US/typos.tsv"` shares English's known typos and vocabulary rather than copying 2 MB
of them.

Packs are found in three places: built in (every directory under `packs/`, embedded by
`orthra-packs`'s build script, so a fresh install works with zero setup; en-US and en-GB today),
`$XDG_DATA_HOME/orthra/packs/` (installed with `orthra pack install uk-UA`, verified by checksum),
and `.orthra/packs/` in a project.

**The acceptance test for this seam:** adding Polish should take a directory and fixtures, with no
change to any Rust code. A haiku agent runs this test for real in Phase 4. **en-GB passed it on
2026-11-05:** `tools/packs.py en-GB` wrote a directory, and no Rust line names it. **pl-PL passed it
on 2026-11-29,** after the seam was fixed: an install reads a dictionary in the encoding its `SET`
names (`ISO8859-2` for Polish) and keeps it as UTF-8. An installed pack's smoke words are in
`corpora/packs/<tag>.txt`, checked by `just pack-smoke <tag>`, since its dictionary is not in the
repository for a test to read.

### Routing by script

A word's script comes from the Unicode Script property of its letters: Latin, Cyrillic, Greek.
Letters of those three stay in one word when they meet, because they look alike (`сount`); any other
script ends a word where it meets them, as Chinese is written against Latin with no space. The word
is checked by the **enabled packs for that script**, and it is accepted if **any** of them accepts
it.

- `languages = ["en-US", "uk-UA"]`: a Ukrainian comment over an English identifier needs no
  switching. Each word goes to the dictionary that can judge it.
- A word in a script no enabled pack covers is not checked. Greek letters in a math comment are not
  flagged. Silence here is deterministic and correct.
- A word whose letters span two scripts goes to the `mixed-script` check, never to a dictionary.

Packs load lazily, on the first word of their script. An enabled pack whose script never appears
costs nothing.

### Translations

A file whose path names a language is a translation, and its strings are in that language: below a
directory that holds translations (`locales/`, `i18n/`, `lang/`, `_locales/`, `messages/`…), a file
or directory named by a language tag, `locales/de.json`, `config/locales/devise.de.yml`,
`public/locales/pt-BR/common.json` (`orthra-packs`, `locale_path.rs`). When no enabled pack speaks
that language, its strings are not checked at all, as a test file's are not; its keys and comments
still are. It is read off the path, never guessed from the words (§1.2's inputs: the path is part of
what a document is). On a project beside orthra, three such files were 8 800 findings, German,
Spanish and French checked as English (2026-11-08).

---

## 5. Checks, and why projections are the unit of cost

phrost learned this the hard way, so it is designed in from the start here. A check never walks the
document. It reads **projections** that the engine computes lazily, once per document revision:

```rust
pub trait Check: Sync {
    fn code(&self) -> CheckCode;          // "unknown-word", "known-typo", ...
    fn run(&self, facts: &DocFacts<'_>, out: &mut Vec<Finding>);
}
// DocFacts: words(), prose_words(), declarations(), sentences(), verdicts() — each memoised.
```

The cost of a pass is **the number of distinct projections, not the number of checks**. A new check
that reuses `words()` and `verdicts()` costs almost nothing. A check that needs a new projection has
to say so in its commit and report a measured delta.

**The built-in checks:**

| code                    | fires when                                           | confidence                           | default severity |
| ----------------------- | ---------------------------------------------------- | ------------------------------------ | ---------------- |
| `known-typo`            | a pack's `typos.tsv` lists the word                  | high; the fix is exact and preferred | warning          |
| `unknown-word`          | no enabled pack for the word's script accepts it     | medium                               | information      |
| `mixed-script`          | the word mixes letters from two scripts              | high                                 | warning          |
| `repeated-word`         | "the the", in prose spans only                       | high                                 | information      |
| `inconsistent-spelling` | a file writes a word the way it clearly writes fewer | high; the fix is the file's way      | warning          |
| `confusable`            | the context tier only (`04-context.md`)              | an opinion; separate `source`        | hint             |

**`inconsistent-spelling` is per file** (built 2026-11-29,
`crates/checks/src/inconsistent_spelling.rs`): a pack's `variants` names another pack and the words
each writes only its own way, en-GB's from VarCon against en-US's (`packs/en-GB/variants.tsv`, 1 312
rows). With both on, a file's prose words in lower case that one pack's dictionary has and the
other's has not are counted each way, and when one way has three or more and three times the
other's, the other's are told, with the first way as their fix. A word a list names, a capital, code
and a word joined by a hyphen (`rust-analyzer`) are not counted. A file is enough: what one file
writes says how it was meant, and its findings stay a function of its own text (§1.2).

**One finding per site.** When two checks claim the same range, the first one in the registry's
order wins. `known-typo` comes before `unknown-word`, so a known typo is never reported twice. That
order is data in the registry, not a `match`.

---

## 6. The lexicon and the verdict cache

Words repeat. A 2 000-line file has thousands of tokens and a few hundred distinct words. So:

- **Interning:** a word is a `WordId`. Text is stored once.
- **Verdict cache:** `FxHashMap<(WordId, PackSetEpoch), Verdict>`. When a config, words-file or pack
  change bumps the epoch, the whole cache is invalidated at once, so a stale verdict cannot survive
  an edit to the word list. That is the bug class `cold == warm` exists to catch. The hit rate is a
  number Phase 1 measures; we expect > 90 % but have not measured it.
- **Project lexicon:** hashed word counts from declarations in the workspace. Like phrost's
  `WordSet`, it is memory proportional to distinct words and never to text. **By frequency, it ranks
  and never accepts** (`CLAUDE.md` §5). Accepting would hide a typo the project repeated everywhere.
- **Declared vocabulary:** what the project _declares_ is accepted everywhere except at the
  declaration itself:
  - the package name, from `Cargo.toml`, `package.json` or `composer.json`;
  - its dependencies' names;
  - its authors' names, which a license header repeats in every file;
  - the parts of every identifier it defines.

  The declaration is still checked, so `recieveMessage` is reported once, where it was defined, and
  not again in each comment that mentions it. A word on a pack's known-typo list is never accepted
  this way. The rule exists because the zero corpus measured it: the project's own name,
  dependencies and identifiers are most of codebook's 10 108 findings on phrost (`02-testing.md`
  level 9).

- **Possessives:** `laravel's` is checked as `laravel`. Without that, every unknown name is reported
  twice, and it is 13 % of codebook's findings on phrost.

---

## 7. The dictionary boundary

```rust
pub trait Dictionary: Send + Sync {
    fn check(&self, word: &str) -> bool;
    fn suggest(&self, word: &str, limit: usize, out: &mut Vec<Candidate>);
}
```

There are two candidate implementations. **Phase 1 decides the default by measurement**, and the
result is written here.

|         | `HunspellDict` (spellbook) | `FstDict` (compiled)                                                   |
| ------- | -------------------------- | ---------------------------------------------------------------------- |
| input   | any `.aff`/`.dic` as-is    | built by `orthra dict build` from a Hunspell dictionary or a word list |
| check   | affix rules at lookup time | a set membership test                                                  |
| suggest | Nuspell's algorithm        | Levenshtein automaton ∩ FST, ranked by frequency                       |
| load    | parse at startup           | read a file, or mmap it                                                |
| risk    | alpha, by its own README   | expanding a morphology-rich language may be large                      |

**Decided for en-US, 2026-11-05: `HunspellDict`, with edit suggestions only.** Measured on spellbook
alone, because every budget held without the second implementation:

- load 17–25 ms;
- RSS 25 MB;
- the whole check 2.6 ms per 2 000 lines;
- suggestions 0.52 ms p95 once spellbook's n-gram pass is off (25 ms with it, for about one point of
  top-1; the table is on `HunspellDict::suggest`).

**Decided for en-US, 2026-11-06: SCOWL size 60, and size 70's additions as rare words.** A pack's
`dictionary = { hunspell = "en_US", rare = "en_US-rare" }` reads a second `.dic` with the same
affixes: the 34 304 lines SCOWL's `en_US-large` (size 70) has and size 60 does not. A rare word is
accepted only where no pack lists it as a known typo. SCOWL's README warns that its larger sizes
hold uncommon words that are common misspellings (`ort`, `calender`), and 137 of crate-ci/typos'
known typos were among them (`incudes`, `algin`, `diaster`). Measured against size 60 alone, and
against size 70 used as the main dictionary:

|                                  |       size 60 |       size 70 |     60 + rare |
| -------------------------------- | ------------: | ------------: | ------------: |
| zero corpus findings             |         2 481 |         2 244 |         2 248 |
| typo sample recall, code / prose | 83.3 / 81.4 % | 83.1 / 80.8 % | 83.1 / 81.0 % |
| real-word typos flagged, code    |        10.8 % |         6.8 % |         9.5 % |
| live heap after `initialize`     |       2.85 MB |       4.93 MB |       4.96 MB |
| pack load                        |         14 ms |         16 ms |         16 ms |

What the rare words silence is real English the smaller list lacks: plurals it does not inflect
(`integrations`, `customizations`, `parsers`), derived forms (`vanishingly`, `reproducibly`,
`decrypting`), and the rare words of a novel's text. Suggestions still come from size 60 alone.

**Decided for en-US, 2026-11-08: SCOWL size 80, tldr-pages' command names, and affixes, all as rare
words.** Measured on the projects beside orthra (foundry, foundry-ui, lineage-interlude, dip-rust,
ferrite, phrost, lspkit, orthra), 2 551 words were reported in files people wrote that no dictionary
accepted, both spellings of English enabled. With these three sources, and 59 words of software
English added by hand to `vocabulary.orthra.txt`, 1 595 are; most of the rest are the projects' own
names, which belong in their words files:

- `rare-words`: sorted lists, each compiled when orthra is to a set read where it is embedded, in
  place of its text (`word_list.rs`, `orthra-dict`'s `word_set`), accepted where no pack lists a
  known typo and never offered. Halving the text a line at a time, a lookup cost several µs, and the
  vocabulary's 2.5; as sets, a few tenths, the cold check 3 to 6 % less and the binary 1.4 MB
  smaller (2026-11-29). The vocabulary is compiled the same way beside its text, which corrections
  read for each entry's spelling. What size 80 adds is `en_US-huge.txt` (`chipset`, `writeback`,
  `natively`), without a plural `en_US.dic` refuses (`feedbacks`, `knowledges`: size 80 lists
  English learners' mistakes) and without a word one edit from a word of size 70 or less. Whole,
  size 80 hid 9 of the typo sample's real typos (`casted`, `plusing`, `repositors`); filtered, 1.
  The names of commands, `commands.txt` (`journalctl`, `wipefs`, `nslookup`), are rare words rather
  than vocabulary because as corrections they were noise: `kubctl` got `busctl` and `keyctl`.
- `prefixes`: `un`, `re`, `sub`, `pre`, `multi`, `non`, `over`, `under`, `auto` on a word the pack
  accepts, of four letters or more (`unconfigured`, `refetched`, `subpool`). A shorter base made
  `recod` of `cod`, and the known typos keep `untill` and `uncorrect` reported.
- `vocabulary-suffixes`: `s` and `es` on a word the vocabulary has and the dictionary does not
  (`datagrams`, `demuxes`). On a dictionary word, `informations` and `feedbacks` would be words.
  `'d`, `'ed` and `'ing` too: `mmap'd`, `malloc'ed`.
- `compounds = { letters = 4, ranks = 2 }`: two words joined, each of four letters or more and in
  the frequency table's two commonest ranks (`statuscode`, `sectionmissing`), are a word where code
  joins words: a name's part, code between backticks, a string or a value. Prose and comments are
  held to the space, since `everytime` is the commonest such mistake on GitHub (47 of 259 716 typos
  fixed); and a dictionary word with an ending it does not take is not two words (`feedbacks`). On
  2026-11-09 it took the zero corpus from 1 455 findings to 1 396, and the typo sample's recall and
  top-1 did not move. Asked everywhere, it took 136 and hid 5 of the 1 111 typos caught.

|                                    |        before |         after |
| ---------------------------------- | ------------: | ------------: |
| zero corpus `unknown-word`, 4 of 5 |         1 108 |           927 |
| typo sample recall, code / prose   | 82.8 / 81.0 % | 82.6 / 80.8 % |
| typo sample top-1, code / prose    | 71.2 / 71.2 % | 71.1 / 71.1 % |
| peak RSS, en-US alone, on lspkit   |         21 MB |         23 MB |

phrost's part of the zero corpus could not be taken on the machine this was measured on. The typo
sample lost five words: `autofocuss` and `flatpack` are typos, `accessors`, `jedis` and `autotools`
are not. The megabyte is the pages of the lists a lookup reads.

`FstDict` was not built for English then, because nothing measured asked for it; macOS's memory did
on 2026-11-09, below.

**Measure both on uk-UA in Phase 4:** load time, RSS, check ns/word, suggest p95, and suggestion
quality (`just ua-gec`). For Ukrainian it is the deciding case. Its morphology is rich enough that
fully expanding it could be big, and big enough that affix rules could be slow. Neither failure is
known in advance. Both implementations may survive, chosen per pack in `pack.toml` — that is a
table, not a fallback.

**Decided for uk-UA, 2026-11-06: `CompiledDict`** (`dictionary = { compiled = "uk_UA" }`). Expanding
dict_uk was neither failure: its 353 211 stems and 92 suffix classes make 3 555 574 forms, and an
FST holds them in 3.9 MB. Measured against spellbook on the same dictionary, with FrequencyWords'
ranks for both:

|                                              |         spellbook |      compiled |
| -------------------------------------------- | ----------------: | ------------: |
| one Ukrainian word checked, whole process    | 0.14 s, 49 MB RSS | 0.02 s, 19 MB |
| UA-GEC's 3 953 texts, 864 000 words, checked |     0.75 s, 85 MB | 0.55 s, 55 MB |
| corrections for UA-GEC's 744 unknown words   |     4.47 s, 59 MB | 1.16 s, 29 MB |
| UA-GEC non-word top-1 / top-5                |     47.1 / 64.6 % | 49.1 / 67.4 % |
| words with no correction, of 599             |                51 |            15 |

- **It accepts what spellbook accepts.** The 15 341 findings on all of UA-GEC are the same, byte for
  byte. Spellbook accepts every compiled form but 28 `+cs=…` entries that `ICONV` makes unreachable
  in both. A differential test holds the two to the same answer on every form of a small dictionary,
  every casing of each, and every form one edit away (`crates/dict/src/compiled/tests.rs`).
- **A correction is every form within two edits** (one, for four letters or fewer), found by walking
  the FST with a bit-parallel Levenshtein automaton. Spellbook found none for 51 of the 599, and its
  n-gram pass, which would, took 150–300 ms a word on this dictionary.
- **And every word a `REP` row makes of it** (built 2026-11-29, `compiled/replace.rs`): the
  misspellings the dictionary's authors expect, offered as one edit away and before the others as
  near, as Hunspell offers them first. `bendzie` gets pl-PL's `będzie`, two edits off, before
  `bandzie`, one; `fone` gets en-US's `phone` before `fine`; `alot` gets `a lot`. dict_uk has no
  `REP`. On the typo sample nothing moved: three of its 2 000 typos are a row's shape, all real
  words (`there` for `their`), which are not flagged. Suggestions cost what they did (helix p95 3.19
  to 3.25 ms before, 3.18 to 3.30 after).
- **And a word run together, as its two words** (built 2026-11-29, `pack/two_words.rs`): a pack that
  names `two-words = { ranks = N }` offers `noone` as `no one` when both parts are words of its
  dictionary among its `N` most written ranks, one edit away and after the words as near, as
  Hunspell offers them: `befor` gets `before` and then `be for`. Two words are not the nearest, so a
  word two edits away is still offered after them. English takes SCOWL's two commonest sizes, which
  leave out `pr`, `ck` and every letter alone (`pat ck` for `patck` was offered from the whole
  dictionary); Polish and Ukrainian their 5 000 most written. On 94 words run together from
  Wikipedia's and codespell's lists of common misspellings (local only), the right pair came first
  for 55 of the 89 flagged and in the first five for 73, against 1 and 1; the rest are a letter
  alone (`witha`) or a known typo with its own fix. On the typo sample one typo's fix fell from
  first to second (`userstand` gets `user stand`, then `understand`), and suggestions on helix cost
  0.3 to 0.9 ms more at p95 (3.83 to 4.05 ms).
- **It is compiled when the pack is installed**, from the `.aff` and `.dic` the install fetched: 1.9
  s for dict_uk. The forms are made in passes of about 8 MB, so the 86 MB of them are never held at
  once. The FST's type is its format, and a new format comes with a new version of every compiled
  pack, so the next start installs it again.
- **What it cannot hold, it refuses**: compounding but of numbers, a suffix with further affixes,
  and the flags that make a form need an affix, forbid it or fix its case. Such a pack keeps
  `hunspell`.

**Decided for English, 2026-11-09: `CompiledDict`, compiled when orthra is**
(`dictionary = { compiled = "en_US", rare = "en_US-rare" }`, and `en_GB`). On macOS, where the
system allocator gives nothing back, spellbook's tables were what kept RSS over its 40 MB budget on
ripgrep and helix (44.6 and 46.4 MB). The compiler learned what SCOWL's `.aff` needs: prefixes, with
a suffix where both say `Y`; `NOSUGGEST`, a word never offered; `COMPOUNDRULE` and `ONLYINCOMPOUND`,
which SCOWL uses for ordinals written with digits, that the segmenter never hands a dictionary; and
the hidden capitalized form Hunspell adds for a word of mixed case, so `GITHUB` is a word and
`Github` is not. The three dictionaries compile in 0.3 s to 0.9 MB of FSTs, embedded, and the `.dic`
files are not. English's corrections are ranked by SCOWL's sizes as frequencies (`frequency.txt`,
sizes 10 to 50), and a correction one edit away is offered without those two away, as Hunspell does.
The frequencies are compiled with the dictionaries, to an FST of each word's rank (`orthra-dict`'s
`ranks`), embedded in place of the text: parsed into a sorted table on the first correction asked
for, they had made that one take 24 ms on the slow VM against 1 for the next, and held 2 MB of heap.
An installed pack's frequency file is compiled to the same table on its first correction. Measured
on the slow VM, against spellbook:

|                                               |       spellbook |                compiled |
| --------------------------------------------- | --------------: | ----------------------: |
| words of the three `.dic` files and the typos |                 | 0 disagree of 1 109 730 |
| live heap after the packs                     |         12.8 MB |                  0.7 MB |
| RSS after `perf`: ripgrep / helix / composer  | 34 / 37 / 30 MB |         25 / 27 / 21 MB |
| pack load                                     |           52 ms |                   32 ms |
| typo sample recall, code / prose              |   82.2 / 80.4 % |           82.2 / 80.4 % |
| typo sample top-1, code / prose               |   70.7 / 70.7 % |           72.0 / 71.2 % |
| typo sample top-5, code / prose               |   76.3 / 75.5 % |           77.0 / 75.8 % |
| suggest p95                                   |         0.96 ms |                 1.70 ms |

The zero corpus's findings are the same. `crates/packs/src/pack/compiled_english.rs` holds the
embedded dictionaries to spellbook's verdict on every third stem in four casings and every third
known typo.

---

## 8. Suggestions

Suggestions are computed for **one word**, on request, and not kept.

**Candidates come from three sources, merged** (`orthra-suggest`):

1. the exact fix from `typos.tsv`, when there is one: a known typo's fixes are its finding's own;
2. every enabled pack for the word's script, each with its dictionary's and its vocabulary's
   corrections: with both spellings of English on, `favourit` gets en-GB's `favourite`;
3. the project's words, what it declares and what its words files list, within an edit of a word of
   four letters or fewer, or two of a longer one: `Kubeflowmsh` gets the `Kubeflowmesh` a file
   declares. A known typo the project declares, a test's `fix_recieve`, is never offered.

**Ranking:** the nearest first, by optimal string alignment (a swap of neighbors is one edit); among
those as near, the project's words first, then each pack's in its own order, how often a word is
written before its spelling. A word one edit away is offered without those two away. If enabled, the
context score (`04-context.md`) can reorder candidates; it can never add one. Keyboard adjacency and
how often the project writes a word are not used. On phrost and helix the project's words cost a
suggestion about 0.1 ms; asking en-GB as well as en-US doubles one, to about 1.8 ms on the VM
(2026-11-29).

**Casing and position are restored.** `Recieve` → `Receive`, `RECIEVE` → `RECEIVE`, and the part of
an identifier is replaced in place: `recieveMessage` → `receiveMessage`.

**What a fix means for an identifier is an open question** (`03-roadmap.md`). Replacing a
declaration alone breaks every use. Two options: offer "replace in this file", or name the fix and
leave the rename to the language's own server. That decision needs users, not an argument.

---

## 9. The server

The server uses `tower-lsp-server` + tokio, the same stack as phrost, including its panic
containment, and names neither: both come through lspkit (`lspkit_runtime::protocol` and
`serve_stdio`), so replacing tower is one change in lspkit for every server.

- **Document store:** text, version, `HostDoc`, the last findings. A buffer is never stored twice.
- **Diagnostics are pushed, to every client,** open files and closed ones alike, each publication
  replacing the last. Pull was tried and dropped (2026-11-05). Zed keeps pulled and pushed
  diagnostics apart, so a file that was both had to be cleared on one channel when it opened. Zed's
  list of a project's problems opens a buffer for each file it shows: the open cleared the file, the
  list let it go, the close published it again, and the list emptied and refilled in a loop. One
  channel says everything. phrost pushes too.
- **Context-tier results arrive later,** and are published again. Results for a stale document
  version are dropped.
- **Code actions** carry their edits whole: a suggestion costs half a millisecond at p95, computed
  for the one word asked about, so nothing is left for `codeAction/resolve`.
- **Positions:** negotiate `positionEncoding`: UTF-8 when the client offers it, UTF-16 otherwise.
  All conversion happens in `orthra-text::LineIndex` and nowhere else.
- **Readiness:** the project is learned off the request path at `initialized`, through
  `orthra-project`, as `orthra check` learns it. Nothing is reported before that, because half a
  project's vocabulary reports the other half's names as unknown words.
- **Every problem in the project, not only the open files':** once the project is learned, what is
  open is answered, and then every file is checked on a fork of the engine, so requests are answered
  meanwhile. The closed files' findings are published, and an editor lists them with the rest. A
  file that opens is published as an open file, one that closes as a closed one, and neither is ever
  cleared in between.
- **Severity:** a warning by default, for every finding. A spelling is not a fault in the code, but
  Zed lists only errors and warnings among a project's problems, and shows an information only where
  it is written. `severity = "information"` in `orthra.toml`, the user's `config.toml` or the
  editor's options says otherwise; the most specific wins.
- **Code actions,** for the word under the cursor: its fixes (a known typo's, or up to five
  suggestions, computed then and for that word only), add it to the project's words or the user's
  (the `orthra.addWord` command, which the server runs), or ignore it in the file (an
  `orthra: ignore` directive, in the file's comment syntax, so the file says it).
- **Watching:** the client is asked to watch `orthra.toml`, `.orthra/words.txt` and the user's
  files. A change is a new pass: the settings read again, the engine rebuilt, the project learned
  and checked, and files that are clean now cleared.
- **Languages** come from `initializationOptions.languages` until the configuration layers exist.

### Configuration layers

| layer    | where                                                        | holds                                            |
| -------- | ------------------------------------------------------------ | ------------------------------------------------ |
| built in | the binary                                                   | en-US and en-GB, hosts, defaults                 |
| user     | `~/.config/orthra/config.toml`, `~/.config/orthra/words.txt` | personal words and languages                     |
| project  | `orthra.toml`, `.orthra/words.txt`, cspell's and VS Code's   | project words, ignored paths, per-glob languages |
| editor   | LSP settings (`lsp.orthra.settings` in Zed)                  | on/off, severities, the context tier             |

Word lists and `languages` are **unions** across the layers, but a language a layer names replaces
the built-in variants of its own: built in, English is either spelling, `languages = ["en-US"]`
makes it American only, and `["uk-UA"]` adds Ukrainian to both. A project that names no variant has
not said which, and on the projects beside orthra a sixth of what en-US alone reported was British
(2026-11-08). For scalar settings, the most specific layer wins: editor, then project, then user,
then built in. Word files are watched. A change bumps the epoch and re-checks the open documents.

**Built (2026-11-05)** in `orthra-project`, and read the same way by `orthra check`,
`orthra explain` and the server:

```toml
# orthra.toml, at the project's root
languages = ["en-GB"]                           # British only, with the user's languages
ignore = ["crates/hosts/src/*/vocabulary.txt"]  # gitignore patterns: files that are not prose
```

- **A words file's word is a word everywhere,** a declaration and a known typo included: somebody
  wrote it down on purpose. It is checked before the verdict cache, so nothing cached goes stale. It
  is a word in every part of a run it names whole, as a word of an `orthra: ignore` directive is:
  `TruStage` is cut in two, and its first part alone is a known typo of `true`. A run ends before a
  possessive, so `TruStage's` is that run too.
- **A project's root** is the nearest directory with an `orthra.toml` or a `.git`, then the nearest
  with a manifest. A member of a Cargo workspace has a manifest of its own, and the repository's
  settings are still its settings.
- **A broken settings file is a problem said out loud:** `orthra check` exits 2, and the server
  shows it. A key that is not a setting is one too.
- **The instruments run `--isolated`,** built-in settings only, so the corpora's numbers do not
  depend on whose machine or which checkout they run in.
- **Test data is ignored in the built-in layer,** before any layer's patterns: `fixtures/`,
  `*-fixtures/`, `__fixtures__/`, `testdata/`, and `tests/data/` and `test/data/` at any depth,
  whole files and in every language. Captured output in a `.txt` has no strings to leave out, it is
  all data. On the projects beside orthra, such directories held 1 330 of the 3 876 words reported
  (2026-11-08); ripgrep's `tests/data/`, 93 of its 230 on the zero corpus (2026-11-09).
- **The editor's layer** is `initialization_options`: `languages` and `severity`.

---

## 10. Determinism as an invariant

Every lexical finding is a function of text, language id, config and packs (`CLAUDE.md` §1.2). The
server carries no second path, no timing, no edit-history state and no fuzzy fallback.

The harness checks this from every direction it can:

- `incremental == from-scratch` — edit history;
- `cold == warm` — caches;
- `shift` — encoding;
- `context-off ⊆ context-on` — the one non-deterministic component.

`02-testing.md` level 4 says how each one runs.
