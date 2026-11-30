//! What every language the lexer reads holds to: a sample read into spans, regions of languages it
//! knows, and a page around PHP read as HTML.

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

/// Every language reads its sample, `lex_sample.*` beside its `lex.toml`, into spans: rules that
/// parse and read nothing, a quote that never closes, fail here before they fail a user. What
/// each sample reads is its host's own test.
#[test]
fn every_language_reads_its_sample() {
    let mut failures = Vec::new();
    // A language only read inside another, Twig's code, has no sample of its own.
    for host in crate::lexical_hosts()
        .iter()
        .filter(|host| !host.sample().is_empty())
    {
        let found = spans(&host, host.sample()).len();
        if found < 5 {
            failures.push(format!(
                "{}: the sample gives {found} spans",
                Host::id(&host)
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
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
