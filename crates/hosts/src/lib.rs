//! Where prose lives in a file: comments, strings, declarations, markup text.
//!
//! A host knows one programming or markup language, and says which ranges of a file are prose and
//! of which kind. It knows nothing about natural languages; that is a pack's job, and the two are
//! orthogonal (`docs/01-architecture.md` §3). Which host reads a file is a table, decided once from
//! its language id or its path. A file no host claims is not checked: silence, not a guess.

use std::fmt;

use orthra_text::TextRange;

use crate::parsed::Parsed;

mod blade;
mod c;
mod cmake;
mod cpp;
mod csharp;
mod css;
mod dart;
mod dockerfile;
mod elixir;
mod elm;
mod erlang;
mod fsharp;
pub mod git_commit;
mod go;
mod graphql;
mod groovy;
mod haskell;
mod hcl;
mod html;
mod ini;
mod java;
mod javascript;
mod json;
mod julia;
mod kotlin;
mod latex;
mod less;
mod lexical_host;
mod lua;
mod make;
pub mod markdown;
mod nix;
mod objc;
mod ocaml;
pub mod parsed;
mod php;
pub mod plain_text;
mod powershell;
mod properties;
mod proto;
mod python;
mod r;
mod rst;
mod ruby;
mod rust;
mod scala;
mod scss;
mod shell;
mod sql;
mod svelte;
mod sweep;
mod swift;
pub mod test_files;
mod toml;
mod tree_sitter_host;
mod tsx;
mod twig;
mod typescript;
mod vue;
mod xml;
mod yaml;
mod zig;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub range: TextRange,
    pub kind: SpanKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanKind {
    /// Text meant to be read: a paragraph, a commit message.
    Prose,
    Comment,
    DocComment,
    String,
    /// A name being declared: the one place an identifier is the author's to fix.
    Declaration,
    /// A value that is code, not text, and so is held to known typos: a string of one token in a
    /// format whose strings are values (`"derive"`, `"source.rust"`), a CI step's shell command.
    Value,
}

/// Facts about a host's text, not behavior.
#[derive(Debug, Clone, Copy, Default)]
pub struct Conventions {
    /// Whether `\n`, `\t` and `\u{e9}` are escapes rather than letters.
    pub backslash_escapes: bool,
    /// Whether a doubled backslash before a letter is an escape too: a shell script writes
    /// `"\\nexport"` for printf and `echo -e`, which read it as a newline and `export`. Elsewhere
    /// `"C:\\network"` is a path, and the `n` is the word's.
    pub doubled_escapes: bool,
    /// What starts a comment that runs to the end of the line: `//`, `#`. `None` for prose, and for
    /// a format that has none (JSON).
    pub line_comment: Option<&'static str>,
    /// What opens and closes a comment, for a language with no line comment: Markdown's `<!--`
    /// and `-->`.
    pub block_comment: Option<(&'static str, &'static str)>,
}

pub trait Host: Send + Sync + fmt::Debug {
    fn id(&self) -> &'static str;
    /// LSP language ids this host answers for.
    fn language_ids(&self) -> &'static [&'static str];
    /// File names and extensions this host claims when there is no language id: `COMMIT_EDITMSG`, `md`.
    /// A name may hold `*` for any run of characters: `LICENSE-*`.
    fn file_names(&self) -> &'static [&'static str];
    fn extensions(&self) -> &'static [&'static str];
    fn conventions(&self) -> Conventions;
    fn spans(&self, text: &str, out: &mut Vec<Span>);

    /// [`Host::spans`], parsing with what `parsed` kept of the document's last check, and keeping
    /// in it what the next check can use. The spans are always the ones `spans` gives for the same
    /// text: what is kept saves work and never changes an answer (`CLAUDE.md` §1.2).
    fn spans_reusing(&self, text: &str, parsed: &mut Parsed, out: &mut Vec<Span>) {
        parsed.clear();
        self.spans(text, out);
    }

    /// Whether this host can read its language: `Err` says why not. A host that cannot yields no
    /// spans, and fails alone.
    /// Words of this language that are words in its files, whatever a dictionary says: `async`,
    /// `usize`, `serde` in Rust. One per line; `#` starts a comment.
    fn vocabulary(&self) -> &'static str {
        ""
    }

    /// Where this language keeps its tests, beyond the `tests` and `test` directories every
    /// language uses: a pattern ending in `/` is a directory anywhere in the path, and any other is
    /// a file name, where `*` stands for any run of characters. See [`test_files`].
    fn test_files(&self) -> &'static [&'static str] {
        &[]
    }

    /// File names this host's language uses for files a tool writes, where `*` stands for any run
    /// of characters: `package-lock.json`, `*.min.js`, `*.pb.go`. Nobody fixes a typo in one, and
    /// its words are other people's names or a minifier's, so no host checks it. See
    /// [`test_files::is_generated`].
    fn generated_files(&self) -> &'static [&'static str] {
        &[]
    }

    fn health(&self) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Debug)]
pub struct Hosts {
    hosts: Vec<Box<dyn Host>>,
}

/// Which engine reads a language that both can.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reader {
    /// The lexer where its findings replace tree-sitter's, tree-sitter elsewhere.
    Measured,
    /// The lexer wherever a language has its rules: to measure one before it replaces.
    Lexer,
    /// Tree-sitter wherever it has a grammar: to measure the lexer against.
    TreeSitter,
}

impl Hosts {
    /// The built-in hosts: each language the lexer reads as well as tree-sitter, measured on real
    /// files, read by the lexer, and the rest by tree-sitter.
    pub fn builtin() -> Hosts {
        Hosts::read_by(Reader::Measured)
    }

    /// The built-in hosts, with each language that has a `lex.toml` read by the lexer: what a
    /// language's rules find before they replace tree-sitter, `--engine lex`.
    pub fn lexical() -> Hosts {
        Hosts::read_by(Reader::Lexer)
    }

    /// The built-in hosts, with each language that has a grammar read by tree-sitter: the first
    /// engine, which the lexer is measured against, `--engine tree-sitter`.
    pub fn tree_sitter() -> Hosts {
        Hosts::read_by(Reader::TreeSitter)
    }

    fn read_by(reader: Reader) -> Hosts {
        let mut hosts: Vec<Box<dyn Host>> = vec![
            Box::new(plain_text::PlainText),
            Box::new(markdown::Markdown),
            Box::new(git_commit::GitCommit),
        ];
        let lexical = lexical_hosts();
        hosts.extend(TREE_SITTER.iter().map(|host| {
            let read_by_lexer = match (reader, host.lex()) {
                (Reader::TreeSitter, _) | (_, None) => false,
                (Reader::Lexer, Some(_)) => true,
                (Reader::Measured, Some(lex)) => lex.replaces,
            };
            match lexical
                .iter()
                .find(|lexical| read_by_lexer && lexical.id() == host.id())
            {
                Some(lexical) => Box::new(lexical) as Box<dyn Host>,
                None => Box::new(*host) as Box<dyn Host>,
            }
        }));
        // The languages only the lexer reads, which no tree-sitter host can stand in for.
        hosts.extend(
            lexical_hosts()
                .iter()
                .filter(|host| host.like().is_none())
                .map(|host| Box::new(host) as Box<dyn Host>),
        );
        hosts.push(Box::new(properties::Properties));
        Hosts { hosts }
    }

    pub fn iter(&self) -> impl Iterator<Item = &dyn Host> {
        self.hosts.iter().map(|host| &**host)
    }

    pub fn for_language(&self, id: &str) -> Option<&dyn Host> {
        self.hosts
            .iter()
            .find(|host| host.language_ids().contains(&id))
            .map(|host| &**host)
    }

    /// The host for a path, by its file name, then by its extension. A file the host names as
    /// generated has none.
    pub fn for_path(&self, path: &str) -> Option<&dyn Host> {
        let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
        let extension = name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase());
        self.hosts
            .iter()
            .find(|host| test_files::names_match(host.file_names(), name))
            .or_else(|| {
                let extension = extension.as_deref()?;
                self.hosts
                    .iter()
                    .find(|host| host.extensions().contains(&extension))
            })
            .map(|host| &**host)
            .filter(|host| !test_files::is_generated(*host, path))
    }
}

/// The hosts tree-sitter reads, in the order a file is offered to them.
const TREE_SITTER: &[&tree_sitter_host::TreeSitterHost] = &[
    &rust::HOST,
    &python::HOST,
    &go::HOST,
    &shell::HOST,
    &php::HOST,
    &toml::HOST,
    &yaml::HOST,
    &sql::HOST,
    &json::HOST,
    &css::HOST,
    &html::HOST,
    &typescript::HOST,
    &tsx::HOST,
    &javascript::HOST,
    &lua::HOST,
    &scss::HOST,
    &less::HOST,
    &kotlin::HOST,
    &java::HOST,
    &swift::HOST,
    &c::HOST,
    &cpp::HOST,
    &ruby::HOST,
    &vue::HOST,
    &svelte::HOST,
    &scala::HOST,
    &groovy::HOST,
    &csharp::HOST,
    &fsharp::HOST,
    &dart::HOST,
    &zig::HOST,
    &objc::HOST,
    &haskell::HOST,
    &ocaml::HOST,
    &ocaml::INTERFACE,
    &elm::HOST,
    &elixir::HOST,
    &erlang::HOST,
    &r::HOST,
    &julia::HOST,
    &powershell::HOST,
    &make::HOST,
    &cmake::HOST,
    &dockerfile::HOST,
    &graphql::HOST,
    &proto::HOST,
    &xml::HOST,
    &rst::HOST,
    &nix::HOST,
    &hcl::HOST,
    &ini::HOST,
];

/// The languages only the lexer reads, with no grammar: templates written inside a page.
const LEXICAL: &[&lexical_host::LexicalGrammar] =
    &[&twig::HOST, &twig::CODE, &blade::HOST, &latex::HOST];

/// A lexical host for each tree-sitter host whose grammar has rules for the lexer (`lex`), and
/// for each language only the lexer reads, made once per process: a language is read by the
/// lexer once its `lex.toml` is written, with no list to add it to.
fn lexical_hosts() -> &'static [lexical_host::LexicalHost] {
    static HOSTS: std::sync::OnceLock<Vec<lexical_host::LexicalHost>> = std::sync::OnceLock::new();
    HOSTS.get_or_init(|| {
        TREE_SITTER
            .iter()
            .filter(|host| host.lex().is_some())
            .map(|host| lexical_host::LexicalHost::new(host))
            .chain(
                LEXICAL
                    .iter()
                    .map(|grammar| lexical_host::LexicalHost::own(grammar)),
            )
            .collect()
    })
}

/// Every language the lexer reads, read once per process: a region of one is another's, the HTML
/// around PHP, so each scan needs them all. In the order of [`lexical_hosts`].
fn lexical_languages() -> &'static orthra_lex::Languages {
    static LANGUAGES: std::sync::OnceLock<orthra_lex::Languages> = std::sync::OnceLock::new();
    LANGUAGES.get_or_init(|| {
        orthra_lex::Languages::new(
            lexical_hosts()
                .iter()
                .map(|host| (Host::id(&host), host.rules())),
        )
    })
}
