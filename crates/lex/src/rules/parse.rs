//! Reading a `lex.toml` into [`Rules`], and indexing them for the scanner.

use rustc_hash::FxHashMap;
use toml::{Table, Value};

use super::{
    CharRule, CommentRule, Css, Declare, Embed, Ends, HeredocRule, Interpolation, Keys, List, Mark,
    Markup, Outside, Rst, Rules, Scope, SkipRule, Starts, Statements, StringRule, Tex, Typed, When,
    Word,
};

impl Rules {
    /// The rules `text`, a `lex.toml`, says. A field of the wrong shape is an error naming it.
    pub fn parse(text: &str) -> Result<Rules, String> {
        let table: Table = text
            .parse()
            .map_err(|err| format!("lex.toml does not parse: {err}"))?;
        let mut rules = Rules {
            reserved: strings(table.get("reserved"), "reserved")?,
            variable: char_of(table.get("variable"), "variable")?,
            specials: text_of(table.get("specials"), "specials")?.unwrap_or_default(),
            jsx: flag(table.get("jsx"), "jsx")?,
            strays: flag(table.get("strays"), "strays")?,
            escape: match char_of(table.get("escape"), "escape")? {
                Some(c) if c.is_ascii() => Some(c as u8),
                Some(c) => return Err(format!("an escape is one ASCII character, not {c:?}")),
                None => None,
            },
            directives: strings(table.get("directives"), "directives")?,
            quoted: text_of(table.get("quoted"), "quoted")?,
            ..Rules::default()
        };
        let identifier = text_of(table.get("identifier"), "identifier")?.unwrap_or_default();
        if !identifier.is_ascii() {
            return Err("`identifier` holds a character that is not ASCII".to_owned());
        }
        rules.endings = text_of(table.get("endings"), "endings")?.unwrap_or_default();
        if !rules.endings.is_ascii() {
            return Err("`endings` holds a character that is not ASCII".to_owned());
        }
        rules.name_bytes = (0u8..128)
            .filter(|byte| {
                byte.is_ascii_alphanumeric()
                    || *byte == b'_'
                    || identifier.as_bytes().contains(byte)
            })
            .fold(0u128, |bits, byte| bits | 1 << byte);
        let mut operators = Vec::new();
        let mut type_words = Vec::new();
        if let Some(regex) = table.get("regex") {
            rules.regex = true;
            rules.regex_lines = flag(regex.get("lines"), "regex.lines")?;
            operators = strings(regex.get("after"), "regex.after")?;
        }
        if let Some(outside) = table.get("outside") {
            rules.outside = Some(Outside {
                open: strings(outside.get("open"), "outside.open")?,
                close: text_of(outside.get("close"), "outside.close")?
                    .ok_or("outside has no `close`")?,
                language: text_of(outside.get("language"), "outside.language")?,
                not: strings(outside.get("not"), "outside.not")?,
            });
        }
        for comment in tables(table.get("comment"), "comment")? {
            let level = char_of(comment.get("level"), "comment.level")?;
            if level.is_some() && comment.get("close").is_none() {
                return Err("a comment with a `level` has no `close`".to_owned());
            }
            rules.comments.push(CommentRule {
                open: text_of(comment.get("open"), "comment.open")?
                    .ok_or("a comment has no `open`")?,
                close: text_of(comment.get("close"), "comment.close")?,
                nested: flag(comment.get("nested"), "comment.nested")?,
                doc: flag(comment.get("doc"), "comment.doc")?,
                docs: strings(comment.get("docs"), "comment.docs")?,
                word_start: flag(comment.get("word_start"), "comment.word_start")?,
                continues: flag(comment.get("continues"), "comment.continues")?,
                joined: flag(comment.get("joined"), "comment.joined")?,
                not: strings(comment.get("not"), "comment.not")?,
                ends: strings(comment.get("ends"), "comment.ends")?,
                level,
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
            let close =
                text_of(string.get("close"), "string.close")?.unwrap_or_else(|| open.clone());
            let escape = char_of(string.get("escape"), "string.escape")?;
            let interpolate = interpolations(string.get("interpolate"))?;
            let nests = if flag(string.get("nest"), "string.nest")? {
                match open.bytes().last() {
                    Some(bracket @ (b'(' | b'[' | b'{' | b'<')) => Some(bracket),
                    _ => {
                        return Err(format!(
                            "a string that nests opens with a bracket: {open:?}"
                        ));
                    }
                }
            } else {
                None
            };
            let holds = match char_of(string.get("holds"), "string.holds")? {
                Some(quote) if quote.is_ascii() => Some(quote as u8),
                Some(quote) => {
                    return Err(format!("a string holds strings of {quote:?}, not ASCII"));
                }
                None => None,
            };
            let stops = match raw {
                Some((_, quote)) => {
                    StringRule::stops_of(quote.encode_utf8(&mut [0; 4]), None, &[], None, None)
                }
                None => StringRule::stops_of(&close, escape, &interpolate, nests, holds),
            };
            rules.strings.push(StringRule {
                close,
                open,
                raw,
                escape,
                escapes: text_of(string.get("escapes"), "string.escapes")?.unwrap_or_default(),
                prefixes: strings(string.get("prefixes"), "string.prefixes")?,
                interpolate,
                skip: flag(string.get("skip"), "string.skip")?,
                whole: flag(string.get("whole"), "string.whole")?,
                cut: string
                    .get("cut")
                    .map_or(Ok(true), |cut| flag(Some(cut), "string.cut"))?,
                value: flag(string.get("value"), "string.value")?,
                doc: flag(string.get("doc"), "string.doc")?,
                repeats: flag(string.get("repeats"), "string.repeats")?,
                commands: flag(string.get("commands"), "string.commands")?,
                doubled: flag(string.get("doubled"), "string.doubled")?,
                annotation: flag(string.get("annotation"), "string.annotation")?,
                holds,
                suffixes: strings(string.get("suffixes"), "string.suffixes")?,
                nests,
                spec: char_of(string.get("spec"), "string.spec")?,
                inside: strings(string.get("inside"), "string.inside")?,
                spaced: flag(string.get("spaced"), "string.spaced")?,
                keys: strings(string.get("keys"), "string.keys")?,
                follows: strings(string.get("follows"), "string.follows")?,
                declares: flag(string.get("declares"), "string.declares")?,
                unless: strings(string.get("unless"), "string.unless")?,
                stops,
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
                skip: flag(heredoc.get("skip"), "heredoc.skip")?,
                tight: flag(heredoc.get("tight"), "heredoc.tight")?,
                capitalized: flag(heredoc.get("capitalized"), "heredoc.capitalized")?,
                languages: match heredoc.get("languages") {
                    None => Vec::new(),
                    Some(Value::Table(languages)) => languages
                        .iter()
                        .map(|(name, language)| {
                            let language = language
                                .as_str()
                                .ok_or("`heredoc.languages` maps a name to a language id")?;
                            Ok((name.as_str().into(), language.into()))
                        })
                        .collect::<Result<_, String>>()?,
                    Some(_) => return Err("`heredoc.languages` is not a table".to_owned()),
                },
            });
        }
        for char_rule in tables(table.get("char"), "char")? {
            rules.chars.push(CharRule {
                quote: char_of(char_rule.get("quote"), "char.quote")?
                    .ok_or("a char has no `quote`")?,
                escape: char_of(char_rule.get("escape"), "char.escape")?,
                prefix: flag(char_rule.get("prefix"), "char.prefix")?,
            });
        }
        if let Some(declare) = table.get("declare") {
            let (skip_marks, skip) = strings(declare.get("skip"), "declare.skip")?
                .into_iter()
                .partition(|skip| !skip.starts_with(crate::scan::is_word_start));
            let types = strings(declare.get("types"), "declare.types")?;
            let type_marks;
            (type_marks, type_words) = types
                .iter()
                .cloned()
                .partition(|ty| !ty.starts_with(crate::scan::is_word_start));
            rules.declare = Declare {
                after: strings(declare.get("after"), "declare.after")?,
                skip,
                skip_marks,
                type_marks,
                types: !types.is_empty(),
                paths: strings(declare.get("paths"), "declare.paths")?,
                patterns: strings(declare.get("patterns"), "declare.patterns")?,
                not_before: strings(declare.get("not_before"), "declare.not_before")?,
                assign: flag(declare.get("assign"), "declare.assign")?,
                closure: char_of(declare.get("closure"), "declare.closure")?,
                arrow: text_of(declare.get("arrow"), "declare.arrow")?,
                rest: text_of(declare.get("rest"), "declare.rest")?,
                postfix: strings(declare.get("postfix"), "declare.postfix")?,
                qualified: strings(declare.get("qualified"), "declare.qualified")?,
                named: text_of(declare.get("named"), "declare.named")?,
                members: strings(declare.get("members"), "declare.members")?,
                forms: match declare.get("forms") {
                    None => None,
                    Some(forms) => Some((
                        text_of(forms.get("ends"), "declare.forms.ends")?
                            .ok_or("`declare.forms` has no `ends`")?,
                        char_of(forms.get("open"), "declare.forms.open")?
                            .ok_or("`declare.forms` has no `open`")?,
                    )),
                },
                typed: match declare.get("typed") {
                    None => None,
                    Some(typed) => Some(Typed {
                        pointers: strings(typed.get("pointers"), "declare.typed.pointers")?,
                        paths: strings(typed.get("paths"), "declare.typed.paths")?,
                        annotation: text_of(typed.get("annotation"), "declare.typed.annotation")?,
                        directive: text_of(typed.get("directive"), "declare.typed.directive")?,
                        after: strings(typed.get("after"), "declare.typed.after")?,
                        before: strings(typed.get("before"), "declare.typed.before")?,
                        keywords: strings(typed.get("keywords"), "declare.typed.keywords")?,
                        classes: strings(typed.get("classes"), "declare.typed.classes")?,
                        templates: strings(typed.get("templates"), "declare.typed.templates")?,
                        parameters: strings(typed.get("parameters"), "declare.typed.parameters")?,
                        operators: strings(typed.get("operators"), "declare.typed.operators")?,
                        constructors: flag(
                            typed.get("constructors"),
                            "declare.typed.constructors",
                        )?,
                        type_parameters: flag(
                            typed.get("type_parameters"),
                            "declare.typed.type_parameters",
                        )?,
                        suffixes: strings(typed.get("suffixes"), "declare.typed.suffixes")?,
                        capitalized: flag(typed.get("capitalized"), "declare.typed.capitalized")?,
                        unions: strings(typed.get("unions"), "declare.typed.unions")?,
                        bodies_end: flag(typed.get("bodies_end"), "declare.typed.bodies_end")?,
                    }),
                },
                statements: match declare.get("statements") {
                    None => None,
                    Some(statements) => Some(Statements {
                        ends: match text_of(statements.get("ends"), "declare.statements.ends")?
                            .as_deref()
                        {
                            None => Ends::Semicolons,
                            Some("lines") => Ends::Lines,
                            Some("values") => Ends::Values,
                            Some("layout") => Ends::Layout,
                            Some(other) => {
                                return Err(format!(
                                    "`declare.statements.ends` is {other:?}, not lines, values or \
                                     layout"
                                ));
                            }
                        },
                        assign: strings(statements.get("assign"), "declare.statements.assign")?,
                        single: strings(statements.get("single"), "declare.statements.single")?,
                        heads: strings(statements.get("heads"), "declare.statements.heads")?,
                        blocks: strings(statements.get("blocks"), "declare.statements.blocks")?
                            .iter()
                            .map(|block| match block.chars().collect::<Vec<_>>()[..] {
                                [c @ ('(' | '[' | '{')] => Ok(c),
                                _ => Err(format!("a statement block opens with {block:?}")),
                            })
                            .collect::<Result<_, _>>()?,
                        begin: strings(statements.get("begin"), "declare.statements.begin")?,
                        docs: strings(statements.get("docs"), "declare.statements.docs")?,
                        functions: flag(
                            statements.get("functions"),
                            "declare.statements.functions",
                        )?,
                        defines: flag(statements.get("defines"), "declare.statements.defines")?,
                        paths: flag(statements.get("paths"), "declare.statements.paths")?,
                        indexed: flag(statements.get("indexed"), "declare.statements.indexed")?,
                        separators: strings(
                            statements.get("separators"),
                            "declare.statements.separators",
                        )?,
                        nested: flag(statements.get("nested"), "declare.statements.nested")?,
                        layout: strings(statements.get("layout"), "declare.statements.layout")?,
                        curried: flag(statements.get("curried"), "declare.statements.curried")?,
                        guards: strings(statements.get("guards"), "declare.statements.guards")?,
                        methods: strings(statements.get("methods"), "declare.statements.methods")?,
                        signatures: strings(
                            statements.get("signatures"),
                            "declare.statements.signatures",
                        )?,
                        sign: text_of(statements.get("sign"), "declare.statements.sign")?,
                    }),
                },
                scopes: Vec::new(),
                mark_scopes: Vec::new(),
                lists: Vec::new(),
                mark_lists: Vec::new(),
            };
            for scope in tables(declare.get("scope"), "declare.scope")? {
                let open = char_of(scope.get("open"), "declare.scope.open")?
                    .ok_or("a scope has no `open`")?;
                if !matches!(open, '(' | '[' | '{' | '<') {
                    return Err(format!("a scope opens with {open:?}, not a bracket or `<`"));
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
                    cancel: strings(scope.get("cancel"), "declare.scope.cancel")?,
                    again: flag(scope.get("again"), "declare.scope.again")?,
                    strings: flag(scope.get("strings"), "declare.scope.strings")?,
                    next: flag(scope.get("next"), "declare.scope.next")?,
                    unnamed: strings(scope.get("unnamed"), "declare.scope.unnamed")?,
                });
            }
            for list in tables(declare.get("list"), "declare.list")? {
                rules.declare.lists.push(List {
                    after: text_of(list.get("after"), "declare.list.after")?
                        .ok_or("a list has no `after`")?,
                    mark: mark(list)?,
                    object: match text_of(list.get("object"), "declare.list.object")? {
                        Some(object) => Some(mark_named(&object, list)?),
                        None => None,
                    },
                    until: text_of(list.get("until"), "declare.list.until")?,
                    ends: strings(list.get("ends"), "declare.list.ends")?,
                    strings: flag(list.get("strings"), "declare.list.strings")?,
                });
            }
        }
        for skip in tables(table.get("skip"), "skip")? {
            rules.skips.push(SkipRule {
                word: text_of(skip.get("word"), "skip.word")?.ok_or("a skip has no `word`")?,
                args: char_of(skip.get("args"), "skip.args")?,
                until: char_of(skip.get("until"), "skip.until")?,
                line: flag(skip.get("line"), "skip.line")?,
                string: flag(skip.get("string"), "skip.string")?,
                after: text_of(skip.get("after"), "skip.after")?,
                not: strings(skip.get("not"), "skip.not")?,
            });
            if rules
                .skips
                .last()
                .is_some_and(|skip| &*skip.word == "*" && skip.after.is_none())
            {
                return Err("a skip of any word, `word = \"*\"`, has no `after`".to_owned());
            }
        }
        for test in tables(table.get("test"), "test")? {
            rules
                .tests
                .push(text_of(test.get("marker"), "test.marker")?.ok_or("a test has no `marker`")?);
        }
        for embed in tables(table.get("embed"), "embed")? {
            let word = flag(embed.get("word"), "embed.word")?;
            let close = text_of(embed.get("close"), "embed.close")?;
            rules.embeds.push(Embed {
                open: text_of(embed.get("open"), "embed.open")?.ok_or("an embed has no `open`")?,
                head: text_of(embed.get("head"), "embed.head")?,
                // A directive ends with its brackets, and has no close of its own.
                close: match close {
                    Some(close) => close,
                    None if word => Box::default(),
                    None => return Err("an embed has no `close`".to_owned()),
                },
                language: text_of(embed.get("language"), "embed.language")?
                    .ok_or("an embed has no `language`")?,
                nocase: flag(embed.get("nocase"), "embed.nocase")?,
                attribute: text_of(embed.get("attribute"), "embed.attribute")?,
                values: strings(embed.get("values"), "embed.values")?,
                inside: flag(embed.get("inside"), "embed.inside")?,
                word,
                args: char_of(embed.get("args"), "embed.args")?,
                skip: flag(embed.get("skip"), "embed.skip")?,
                requires: flag(embed.get("requires"), "embed.requires")?,
            });
        }
        if let Some(keys) = table.get("keys") {
            let mut headers = Vec::new();
            if let Some(list) = keys.get("headers") {
                let Value::Array(pairs) = list else {
                    return Err("`keys.headers` is not a list of pairs".to_owned());
                };
                for pair in pairs {
                    match pair.as_array().map(|pair| pair.as_slice()) {
                        Some([Value::String(open), Value::String(close)]) => {
                            headers.push((open.as_str().into(), close.as_str().into()));
                        }
                        _ => return Err("`keys.headers` lists something not a pair".to_owned()),
                    }
                }
            }
            rules.keys = Some(Keys {
                marks: strings(keys.get("marks"), "keys.marks")?,
                spaced: flag(keys.get("spaced"), "keys.spaced")?,
                free: flag(keys.get("free"), "keys.free")?,
                dotted: char_of(keys.get("dotted"), "keys.dotted")?,
                headers,
                plain: flag(keys.get("plain"), "keys.plain")?,
                blocks: strings(keys.get("blocks"), "keys.blocks")?,
                items: text_of(keys.get("items"), "keys.items")?,
                values: strings(keys.get("values"), "keys.values")?,
                values_open: strings(keys.get("values_open"), "keys.values_open")?,
                literals: strings(keys.get("literals"), "keys.literals")?,
                tags: strings(keys.get("tags"), "keys.tags")?
                    .iter()
                    .map(|tag| match tag.as_bytes() {
                        [byte] if byte.is_ascii_punctuation() => Ok(*byte),
                        _ => Err(format!("a tag opens with {tag:?}, not one mark")),
                    })
                    .collect::<Result<_, _>>()?,
            });
        }
        if let Some(css) = table.get("css") {
            rules.css = Some(Css {
                variables: strings(css.get("variables"), "css.variables")?
                    .iter()
                    .map(|variable| match variable.as_bytes() {
                        [byte] => Ok(*byte),
                        _ => Err(format!(
                            "a variable is written with {variable:?}, not one mark"
                        )),
                    })
                    .collect::<Result<_, _>>()?,
                placeholders: flag(css.get("placeholders"), "css.placeholders")?,
                mixins: strings(css.get("mixins"), "css.mixins")?,
                mixin_classes: flag(css.get("mixin_classes"), "css.mixin_classes")?,
                interpolations: strings(css.get("interpolations"), "css.interpolations")?,
            });
        }
        if let Some(tex) = table.get("tex") {
            rules.tex = Some(Tex {
                skip: strings(tex.get("skip"), "tex.skip")?,
                first: strings(tex.get("first"), "tex.first")?,
                environments: strings(tex.get("environments"), "tex.environments")?,
            });
        }
        if let Some(rst) = table.get("rst") {
            rules.rst = Some(Rst {
                prose: strings(rst.get("prose"), "rst.prose")?,
                titled: strings(rst.get("titled"), "rst.titled")?,
                options: strings(rst.get("options"), "rst.options")?,
            });
        }
        if let Some(markup) = table.get("markup") {
            let mut read = Markup {
                entity: char_of(markup.get("entity"), "markup.entity")?,
                attributes: strings(markup.get("attributes"), "markup.attributes")?,
                skip: strings(markup.get("skip"), "markup.skip")?,
                when: Vec::new(),
                values: flag(markup.get("values"), "markup.values")?,
                quoted: flag(markup.get("quoted"), "markup.quoted")?,
                cased: flag(markup.get("cased"), "markup.cased")?,
                namespaces: flag(markup.get("namespaces"), "markup.namespaces")?,
            };
            for when in tables(markup.get("when"), "markup.when")? {
                read.when.push(When {
                    tag: text_of(when.get("tag"), "markup.when.tag")?
                        .ok_or("a `when` has no `tag`")?,
                    attribute: text_of(when.get("attribute"), "markup.when.attribute")?
                        .ok_or("a `when` has no `attribute`")?,
                    keys: strings(when.get("keys"), "markup.when.keys")?,
                    values: strings(when.get("values"), "markup.when.values")?,
                });
            }
            rules.markup = Some(read);
        }
        rules.index(&operators, &type_words);
        Ok(rules)
    }

    /// What the scanner looks up instead of asking every rule: the first bytes, the openers and
    /// the words.
    fn index(&mut self, operators: &[Box<str>], type_words: &[Box<str>]) {
        let mut first = vec![0u8; 256];
        let mut mark = |text: &str, bit: u8| {
            if let Some(byte) = text.bytes().next() {
                first[usize::from(byte)] |= bit;
            }
        };
        for rule in &self.comments {
            mark(&rule.open, Starts::COMMENT);
        }
        let mut openers = Vec::new();
        for (index, rule) in self.strings.iter().enumerate() {
            for prefix in std::iter::once("").chain(rule.prefixes.iter().map(|p| &**p)) {
                openers.push((
                    format!("{prefix}{}", rule.open).into_boxed_str(),
                    index,
                    prefix.len(),
                ));
            }
        }
        openers.sort_by_key(|(opener, _, _)| std::cmp::Reverse(opener.len()));
        let mut callers: Vec<Box<str>> = Vec::new();
        for word in self.strings.iter().flat_map(|rule| &rule.inside) {
            if !callers.contains(word) {
                callers.push(word.clone());
            }
        }
        self.callers = callers;
        for (opener, _, _) in &openers {
            mark(opener, Starts::STRING);
        }
        for rule in &self.heredocs {
            mark(&rule.open, Starts::HEREDOC);
        }
        for rule in &self.chars {
            mark(rule.quote.encode_utf8(&mut [0; 4]), Starts::CHAR);
        }
        for marker in &self.tests {
            mark(marker, Starts::TEST);
        }
        if let Some(outside) = &self.outside {
            mark(&outside.close, Starts::CLOSE);
        }
        if self.regex {
            mark("/", Starts::REGEX);
        }
        if self.jsx {
            mark("<", Starts::JSX);
        }
        let mut words: FxHashMap<Box<str>, Word> = FxHashMap::default();
        let declare = &self.declare;
        for word in &self.reserved {
            words.entry(word.clone()).or_default().reserved = true;
        }
        for word in &declare.skip {
            words.entry(word.clone()).or_default().skip = true;
        }
        for word in &declare.after {
            match word.strip_suffix('!') {
                Some(bare) => words.entry(bare.into()).or_default().bang = true,
                None => words.entry(word.clone()).or_default().after = true,
            }
        }
        for word in &declare.paths {
            words.entry(word.clone()).or_default().path = true;
        }
        for word in &declare.patterns {
            words.entry(word.clone()).or_default().pattern = true;
        }
        for word in &declare.members {
            words.entry(word.clone()).or_default().member = true;
        }
        for (index, scope) in declare.scopes.iter().enumerate() {
            words
                .entry(scope.after.clone())
                .or_default()
                .scopes
                .push(index);
        }
        let mark_lists: Vec<usize> = (declare.lists.iter().enumerate())
            .filter(|(_, list)| {
                !list
                    .after
                    .starts_with(|c: char| c == '_' || c.is_alphabetic())
            })
            .map(|(index, _)| index)
            .collect();
        let mark_scopes: Vec<usize> = (declare.scopes.iter().enumerate())
            .filter(|(_, scope)| {
                !scope
                    .after
                    .starts_with(|c: char| c == '_' || c.is_alphabetic())
            })
            .map(|(index, _)| index)
            .collect();
        for (index, list) in declare.lists.iter().enumerate() {
            words
                .entry(list.after.clone())
                .or_default()
                .lists
                .push(index);
        }
        for (index, skip) in self.skips.iter().enumerate() {
            if &*skip.word == "*" {
                self.any_skip = Some(index);
                continue;
            }
            words.entry(skip.word.clone()).or_default().skip_rule = Some(index);
        }
        for word in operators {
            words.entry(word.clone()).or_default().operator = true;
        }
        for word in &declare.not_before {
            words.entry(word.clone()).or_default().not_before = true;
        }
        for word in type_words {
            words.entry(word.clone()).or_default().type_start = true;
        }
        if let Some(typed) = &declare.typed {
            for word in &typed.after {
                words.entry(word.clone()).or_default().opens = true;
            }
            for word in &typed.before {
                words.entry(word.clone()).or_default().ends = true;
            }
            for word in &typed.keywords {
                words.entry(word.clone()).or_default().primitive = true;
            }
            for word in &typed.classes {
                words.entry(word.clone()).or_default().class = true;
            }
            for word in &typed.templates {
                words.entry(word.clone()).or_default().template = true;
            }
            for word in &typed.parameters {
                words.entry(word.clone()).or_default().parameter = true;
            }
            for word in &typed.operators {
                words.entry(word.clone()).or_default().operator_name = true;
            }
        }
        if let Some(statements) = &declare.statements {
            for word in &statements.heads {
                words.entry(word.clone()).or_default().head = true;
            }
            for word in &statements.docs {
                words.entry(word.clone()).or_default().documented = true;
            }
            for word in statements
                .single
                .iter()
                .filter(|w| w.starts_with(crate::scan::is_word_start))
            {
                words.entry(word.clone()).or_default().single = true;
            }
        }
        if let Some(markup) = &self.markup {
            let mut values: Vec<u8> = self
                .comments
                .iter()
                .map(|rule| &*rule.open)
                .chain(self.embeds.iter().map(|embed| &*embed.open))
                .filter_map(|open| open.bytes().next())
                .filter(|byte| *byte != b'<')
                .collect();
            values.sort_unstable();
            values.dedup();
            let mut stops = values.clone();
            stops.push(b'<');
            stops.extend(markup.entity.and_then(|c| u8::try_from(c).ok()));
            stops.sort_unstable();
            stops.dedup();
            self.markup_stops = stops;
            self.value_stops = values;
        }
        self.first = first;
        self.openers = openers;
        self.words = words;
        self.declare.mark_scopes = mark_scopes;
        self.declare.mark_lists = mark_lists;
    }
}

fn mark(table: &Table) -> Result<Mark, String> {
    match text_of(table.get("mark"), "mark")? {
        Some(name) => mark_named(&name, table),
        None => Err("a scope or a list has no `mark`".to_owned()),
    }
}

fn mark_named(name: &str, table: &Table) -> Result<Mark, String> {
    let word = || -> Result<Box<str>, String> {
        text_of(table.get("word"), "word")?.ok_or_else(|| "`mark = \"after\"` has no `word`".into())
    };
    match name {
        "named" => Ok(Mark::Named),
        "variables" => Ok(Mark::Variables),
        "first" => Ok(Mark::First),
        "assigned" => Ok(Mark::Assigned),
        "params" => Ok(Mark::Params),
        "members" => Ok(Mark::Members),
        "keys" => Ok(Mark::Keys),
        "names" => Ok(Mark::Names),
        "fields" => Ok(Mark::Fields),
        "lines" => Ok(Mark::Lines),
        "words" => Ok(Mark::Words),
        "keywords" => Ok(Mark::Keywords(strings(table.get("keywords"), "keywords")?)),
        "after" => Ok(Mark::After(word()?)),
        other => Err(format!("`mark = {other:?}` is not a mark")),
    }
}

fn interpolations(value: Option<&Value>) -> Result<Vec<Interpolation>, String> {
    strings(value, "interpolate")?
        .into_iter()
        .map(|open| {
            // The last bracket it holds is the one the code is in.
            let bracket = open.char_indices().rfind(|(_, c)| matches!(c, '{' | '('));
            let mut chars = open.chars();
            match (chars.next(), chars.next(), bracket) {
                (Some(variable), None, None) => Ok(Interpolation::Variable(variable)),
                (_, _, Some((at, bracket))) => Ok(Interpolation::Block {
                    code: at + 1,
                    close: if bracket == '{' { '}' } else { ')' },
                    open,
                }),
                // `$@`, `$1`: a shell's parameters, as written.
                _ => Ok(Interpolation::Fixed(open)),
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
