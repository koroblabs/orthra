//! A language's lexical rules, read from its `lex.toml`: what opens and closes its comments and
//! strings, what declares a name, and what is skipped. Data, so that a language is a file and not
//! code. Every field is optional; a file of none reads every word as code.
//!
//! ```toml
//! reserved = ["fn", "let", "mut"]       # words never declared
//! variable = "$"                         # a name after it is a variable: PHP's `$user`
//! outside = { open = ["<?php"], close = "?>" }  # text outside these is not the language's
//!
//! [[comment]]
//! open = "///"
//! doc = true                             # a doc comment
//! not = ["////"]                         # unless one of these starts here
//! [[comment]]
//! open = "/*"
//! close = "*/"                           # a block; without `close`, the comment ends its line
//! nested = true
//! ends = ["?>"]                          # what else ends a line comment
//!
//! [[string]]
//! open = '"'                             # `close` is `open` unless given
//! escape = '\'                           # the content is cut around each escape
//! escapes = "\\'"                         # what may follow it to make one; any, unless given
//! prefixes = ["b"]                       # letters that may come right before `open`
//! interpolate = ["$", "{$"]              # `$name`, or code up to the `}` matching its `{`
//! [[string]]
//! open = "r"
//! raw = "#"                              # `r#"..."#`: as many after `close` as before `quote`
//! quote = '"'
//! [[string]]
//! open = "`"
//! skip = true                            # read past, and nothing in it checked
//!
//! [[heredoc]]
//! open = "<<<"                           # `<<<END` ... `END`
//! raw = "'"                              # `<<<'END'` is not interpolated
//!
//! [[char]]
//! quote = "'"                            # `'a'` is a character, `'a` a lifetime, and neither a string
//! escape = '\'
//!
//! [declare]
//! after = ["fn", "struct"]               # the next name after one of these is declared
//! skip = ["mut"]                         # read past between the word and the name
//! paths = ["namespace"]                  # every part of the name after one of these: `App\Models`
//! patterns = ["let"]                     # the name is a pattern's: not when `(`, `{`, `::` or
//!                                        # `!` follows it, `let Some(x)`
//! assign = true                          # a variable right before `=` is declared
//! closure = "|"                          # names between two of these where a value begins:
//!                                        # Rust's `|a, b|`, not the `|` of `a | b`
//! [[declare.scope]]
//! after = "fn"                           # in the first `(` after this word
//! open = "("
//! mark = "named"                         # named: a name right before `:`; variables: every
//!                                        # variable; first: the first name of each item;
//!                                        # keywords: the name after one of `keywords`;
//!                                        # after: every variable after the word `word`
//! generics = true                        # a `(` inside `<...>` before it is not the one
//! depth = 2                              # the names one bracket further in: the fields of
//!                                        # `Shape { Rect { width: u32 } }` (1 unless given)
//! [[declare.list]]
//! after = "const"                        # up to the next `;`:
//! mark = "assigned"                      # assigned: a name right before `=`; after: the name
//!                                        # after the word `word`
//!
//! [[skip]]
//! word = "cfg"
//! args = "("                             # what the brackets after the word hold
//! [[skip]]
//! word = "require"
//! until = ";"                            # up to the character, or the end of the code
//!
//! [[test]]
//! marker = "#[test]"                     # the item after it, to the end of its `{...}`, is test code
//! ```

use toml::{Table, Value};

/// A language's rules, ready to scan with.
#[derive(Debug, Default)]
pub struct Rules {
    pub(crate) reserved: Vec<Box<str>>,
    pub(crate) variable: Option<char>,
    pub(crate) outside: Option<Outside>,
    /// Longest `open` first.
    pub(crate) comments: Vec<CommentRule>,
    /// Longest `open` first.
    pub(crate) strings: Vec<StringRule>,
    pub(crate) heredocs: Vec<HeredocRule>,
    pub(crate) chars: Vec<CharRule>,
    pub(crate) declare: Declare,
    pub(crate) skips: Vec<SkipRule>,
    pub(crate) tests: Vec<Box<str>>,
}

#[derive(Debug)]
pub(crate) struct Outside {
    pub(crate) open: Vec<Box<str>>,
    pub(crate) close: Box<str>,
}

#[derive(Debug)]
pub(crate) struct CommentRule {
    pub(crate) open: Box<str>,
    pub(crate) close: Option<Box<str>>,
    pub(crate) nested: bool,
    pub(crate) doc: bool,
    pub(crate) not: Vec<Box<str>>,
    pub(crate) ends: Vec<Box<str>>,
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
}

#[derive(Debug, Clone)]
pub(crate) enum Interpolation {
    /// `$name`, `$user->name`, `$rows[0]`.
    Variable(char),
    /// Code up to the `}` that closes the brace this holds: `{$user->name}`, `${name}`.
    Block(Box<str>),
}

#[derive(Debug)]
pub(crate) struct HeredocRule {
    pub(crate) open: Box<str>,
    /// The quote around the terminator that turns interpolation off: PHP's nowdoc `<<<'END'`.
    pub(crate) raw: Option<char>,
    pub(crate) escape: Option<char>,
    pub(crate) escapes: Box<str>,
    pub(crate) interpolate: Vec<Interpolation>,
}

#[derive(Debug)]
pub(crate) struct CharRule {
    pub(crate) quote: char,
    pub(crate) escape: Option<char>,
}

#[derive(Debug, Default)]
pub(crate) struct Declare {
    pub(crate) after: Vec<Box<str>>,
    pub(crate) skip: Vec<Box<str>>,
    pub(crate) paths: Vec<Box<str>>,
    pub(crate) patterns: Vec<Box<str>>,
    pub(crate) assign: bool,
    pub(crate) closure: Option<char>,
    pub(crate) scopes: Vec<Scope>,
    pub(crate) lists: Vec<List>,
}

#[derive(Debug)]
pub(crate) struct Scope {
    pub(crate) after: Box<str>,
    pub(crate) open: char,
    pub(crate) mark: Mark,
    pub(crate) generics: bool,
    /// How many brackets in from the scope's own its names are: 1, or 2 for a variant's fields.
    pub(crate) depth: u32,
}

#[derive(Debug, Clone)]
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
}

#[derive(Debug)]
pub(crate) struct List {
    pub(crate) after: Box<str>,
    pub(crate) mark: Mark,
}

#[derive(Debug)]
pub(crate) struct SkipRule {
    pub(crate) word: Box<str>,
    pub(crate) args: Option<char>,
    pub(crate) until: Option<char>,
}

impl Rules {
    /// The rules `text`, a `lex.toml`, says. A field of the wrong shape is an error naming it.
    pub fn parse(text: &str) -> Result<Rules, String> {
        let table: Table = text
            .parse()
            .map_err(|err| format!("lex.toml does not parse: {err}"))?;
        let mut rules = Rules {
            reserved: strings(table.get("reserved"), "reserved")?,
            variable: char_of(table.get("variable"), "variable")?,
            ..Rules::default()
        };
        if let Some(outside) = table.get("outside") {
            rules.outside = Some(Outside {
                open: strings(outside.get("open"), "outside.open")?,
                close: text_of(outside.get("close"), "outside.close")?
                    .ok_or("outside has no `close`")?,
            });
        }
        for comment in tables(table.get("comment"), "comment")? {
            rules.comments.push(CommentRule {
                open: text_of(comment.get("open"), "comment.open")?
                    .ok_or("a comment has no `open`")?,
                close: text_of(comment.get("close"), "comment.close")?,
                nested: flag(comment.get("nested"), "comment.nested")?,
                doc: flag(comment.get("doc"), "comment.doc")?,
                not: strings(comment.get("not"), "comment.not")?,
                ends: strings(comment.get("ends"), "comment.ends")?,
            });
        }
        rules
            .comments
            .sort_by_key(|rule| std::cmp::Reverse(rule.open.len()));
        for string in tables(table.get("string"), "string")? {
            let open =
                text_of(string.get("open"), "string.open")?.ok_or("a string has no `open`")?;
            let raw = match char_of(string.get("raw"), "string.raw")? {
                Some(repeat) => Some((
                    repeat,
                    char_of(string.get("quote"), "string.quote")?
                        .ok_or("a raw string has no `quote`")?,
                )),
                None => None,
            };
            rules.strings.push(StringRule {
                close: text_of(string.get("close"), "string.close")?
                    .unwrap_or_else(|| open.clone()),
                open,
                raw,
                escape: char_of(string.get("escape"), "string.escape")?,
                escapes: text_of(string.get("escapes"), "string.escapes")?.unwrap_or_default(),
                prefixes: strings(string.get("prefixes"), "string.prefixes")?,
                interpolate: interpolations(string.get("interpolate"))?,
                skip: flag(string.get("skip"), "string.skip")?,
            });
        }
        rules
            .strings
            .sort_by_key(|rule| std::cmp::Reverse(rule.open.len()));
        for heredoc in tables(table.get("heredoc"), "heredoc")? {
            rules.heredocs.push(HeredocRule {
                open: text_of(heredoc.get("open"), "heredoc.open")?
                    .ok_or("a heredoc has no `open`")?,
                raw: char_of(heredoc.get("raw"), "heredoc.raw")?,
                escape: char_of(heredoc.get("escape"), "heredoc.escape")?,
                escapes: text_of(heredoc.get("escapes"), "heredoc.escapes")?.unwrap_or_default(),
                interpolate: interpolations(heredoc.get("interpolate"))?,
            });
        }
        for char_rule in tables(table.get("char"), "char")? {
            rules.chars.push(CharRule {
                quote: char_of(char_rule.get("quote"), "char.quote")?
                    .ok_or("a char has no `quote`")?,
                escape: char_of(char_rule.get("escape"), "char.escape")?,
            });
        }
        if let Some(declare) = table.get("declare") {
            rules.declare = Declare {
                after: strings(declare.get("after"), "declare.after")?,
                skip: strings(declare.get("skip"), "declare.skip")?,
                paths: strings(declare.get("paths"), "declare.paths")?,
                patterns: strings(declare.get("patterns"), "declare.patterns")?,
                assign: flag(declare.get("assign"), "declare.assign")?,
                closure: char_of(declare.get("closure"), "declare.closure")?,
                scopes: Vec::new(),
                lists: Vec::new(),
            };
            for scope in tables(declare.get("scope"), "declare.scope")? {
                let open = char_of(scope.get("open"), "declare.scope.open")?
                    .ok_or("a scope has no `open`")?;
                if !matches!(open, '(' | '[' | '{') {
                    return Err(format!("a scope opens with {open:?}, not a bracket"));
                }
                rules.declare.scopes.push(Scope {
                    after: text_of(scope.get("after"), "declare.scope.after")?
                        .ok_or("a scope has no `after`")?,
                    open,
                    mark: mark(scope)?,
                    generics: flag(scope.get("generics"), "declare.scope.generics")?,
                    depth: match scope.get("depth") {
                        None => 1,
                        Some(Value::Integer(depth @ 1..=4)) => *depth as u32,
                        Some(_) => return Err("`declare.scope.depth` is not 1 to 4".to_owned()),
                    },
                });
            }
            for list in tables(declare.get("list"), "declare.list")? {
                rules.declare.lists.push(List {
                    after: text_of(list.get("after"), "declare.list.after")?
                        .ok_or("a list has no `after`")?,
                    mark: mark(list)?,
                });
            }
        }
        for skip in tables(table.get("skip"), "skip")? {
            rules.skips.push(SkipRule {
                word: text_of(skip.get("word"), "skip.word")?.ok_or("a skip has no `word`")?,
                args: char_of(skip.get("args"), "skip.args")?,
                until: char_of(skip.get("until"), "skip.until")?,
            });
        }
        for test in tables(table.get("test"), "test")? {
            rules
                .tests
                .push(text_of(test.get("marker"), "test.marker")?.ok_or("a test has no `marker`")?);
        }
        Ok(rules)
    }
}

fn mark(table: &Table) -> Result<Mark, String> {
    let word = || -> Result<Box<str>, String> {
        text_of(table.get("word"), "word")?.ok_or_else(|| "`mark = \"after\"` has no `word`".into())
    };
    match text_of(table.get("mark"), "mark")?.as_deref() {
        Some("named") => Ok(Mark::Named),
        Some("variables") => Ok(Mark::Variables),
        Some("first") => Ok(Mark::First),
        Some("assigned") => Ok(Mark::Assigned),
        Some("keywords") => Ok(Mark::Keywords(strings(table.get("keywords"), "keywords")?)),
        Some("after") => Ok(Mark::After(word()?)),
        Some(other) => Err(format!("`mark = {other:?}` is not a mark")),
        None => Err("a scope or a list has no `mark`".to_owned()),
    }
}

fn interpolations(value: Option<&Value>) -> Result<Vec<Interpolation>, String> {
    strings(value, "interpolate")?
        .into_iter()
        .map(|open| {
            let mut chars = open.chars();
            match (chars.next(), chars.next()) {
                (Some(variable), None) => Ok(Interpolation::Variable(variable)),
                _ if open.contains('{') => Ok(Interpolation::Block(open)),
                _ => Err(format!(
                    "interpolation {open:?} is neither one character nor holds a `{{`"
                )),
            }
        })
        .collect()
}

fn tables<'a>(value: Option<&'a Value>, field: &str) -> Result<Vec<&'a Table>, String> {
    match value {
        None => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_table()
                    .ok_or_else(|| format!("`{field}` lists a non-table"))
            })
            .collect(),
        Some(_) => Err(format!("`{field}` is not a list of tables")),
    }
}

fn strings(value: Option<&Value>, field: &str) -> Result<Vec<Box<str>>, String> {
    match value {
        None => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map(Box::from)
                    .ok_or_else(|| format!("`{field}` lists a non-string"))
            })
            .collect(),
        Some(_) => Err(format!("`{field}` is not a list of strings")),
    }
}

fn text_of(value: Option<&Value>, field: &str) -> Result<Option<Box<str>>, String> {
    match value {
        None => Ok(None),
        Some(Value::String(text)) if !text.is_empty() => Ok(Some(text.as_str().into())),
        Some(_) => Err(format!("`{field}` is not a non-empty string")),
    }
}

fn char_of(value: Option<&Value>, field: &str) -> Result<Option<char>, String> {
    let Some(text) = text_of(value, field)? else {
        return Ok(None);
    };
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Ok(Some(c)),
        _ => Err(format!("`{field}` is not one character")),
    }
}

fn flag(value: Option<&Value>, field: &str) -> Result<bool, String> {
    match value {
        None => Ok(false),
        Some(Value::Boolean(flag)) => Ok(*flag),
        Some(_) => Err(format!("`{field}` is not true or false")),
    }
}
