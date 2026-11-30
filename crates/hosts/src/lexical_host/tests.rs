//! The lexer reads a language as its tree-sitter host does, while both engines exist: the same
//! spans on the same text, whatever each engine finds them with.

use expect_test::expect;

use crate::{Host, Span};

fn spans(host: &dyn Host, text: &str) -> Vec<Span> {
    let mut out = Vec::new();
    host.spans(text, &mut out);
    out
}

/// Every language a language's rules hand a region to, an embed's or a named heredoc's, is one the
/// lexer has rules for: a name mistyped would leave the region read as no language, or a string.
#[test]
fn every_region_is_a_language_the_lexer_reads() {
    let languages = crate::lexical_languages();
    let mut unknown = Vec::new();
    for (index, host) in crate::lexical_hosts().iter().enumerate() {
        let Ok(rules) = languages.rules(index) else {
            continue;
        };
        for region in rules.regions() {
            if languages.index(region).is_none() {
                unknown.push(format!("{}: {region}", Host::id(&host)));
            }
        }
    }
    assert!(unknown.is_empty(), "regions of no language: {unknown:?}");
}

/// Every language with rules for the lexer reads its sample, `lex_sample.*` beside its
/// `lex.toml`, as its tree-sitter host does. A language is added by writing the two files and
/// naming them in its grammar's `lex`; this test is its test.
///
/// Where the lexer reads a region by another language's rules, a page's `<script>`, it finds
/// what tree-sitter, which injects no language, leaves unread: those spans are its own.
#[test]
fn every_language_with_rules_reads_its_sample_as_tree_sitter_does() {
    let mut failures = Vec::new();
    let languages = crate::lexical_languages();
    for host in crate::lexical_hosts() {
        // A language only the lexer reads has its own test.
        let Some(like) = host.like() else {
            continue;
        };
        let sample = host.sample();
        let parsed = spans(&like, sample);
        let own = languages.index(host.id());
        let mut tokens = Vec::new();
        if let Some(own) = own {
            languages.scan(sample, own, &mut tokens);
        }
        let foreign: Vec<_> = tokens
            .iter()
            .filter(|token| Some(usize::from(token.language)) != own)
            .map(|token| token.range)
            .collect();
        let lexed: Vec<Span> = spans(&host, sample)
            .into_iter()
            .filter(|span| {
                parsed.contains(span)
                    || !foreign.iter().any(|range| range.contains_range(span.range))
            })
            .collect();
        if lexed.len() < 5 {
            failures.push(format!(
                "{}: the sample gives {} spans",
                host.id(),
                lexed.len()
            ));
        }
        if lexed == parsed {
            continue;
        }
        let show = |span: &Span| {
            format!(
                "{} {:?} {:?}",
                u32::from(span.range.start()),
                span.kind,
                &sample[span.range]
            )
        };
        let only_lexed: Vec<String> = lexed
            .iter()
            .filter(|s| !parsed.contains(s))
            .take(5)
            .map(show)
            .collect();
        let only_parsed: Vec<String> = parsed
            .iter()
            .filter(|s| !lexed.contains(s))
            .take(5)
            .map(show)
            .collect();
        failures.push(format!(
            "{}: the lexer alone finds {only_lexed:?}, tree-sitter alone {only_parsed:?}",
            host.id()
        ));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The page around PHP is HTML, read by HTML's rules, which tree-sitter's PHP host leaves
/// unread; PHP's short open tag opens PHP, and `<?xml` does not.
#[test]
fn the_html_around_php_is_read_as_html() {
    let text = r#"<p title="A tooltip">Fish &amp; chips.</p>
<?php $greeting = "hello there"; ?>
<p>More text.</p>
<? echo $count; ?>
<?xml version="1.0"?>
<code>not prose</code>
"#;
    let php = crate::lexical_hosts()
        .iter()
        .find(|host| host.id() == "php")
        .expect("PHP has rules");
    let shown: Vec<String> = spans(&php, text)
        .iter()
        .map(|span| format!("{:?} {:?}", span.kind, &text[span.range]))
        .collect();
    expect![[r#"
        String "A tooltip"
        Prose "Fish"
        Prose "chips."
        Declaration "greeting"
        String "hello there"
        Prose "More text.""#]]
    .assert_eq(&shown.join("\n"));
}
