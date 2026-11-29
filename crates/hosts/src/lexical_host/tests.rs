//! The lexer reads a language as its tree-sitter host does, while both engines exist: the same
//! spans on the same text, whatever each engine finds them with.

use expect_test::expect;

use crate::{Host, Span};

fn spans(host: &dyn Host, text: &str) -> Vec<Span> {
    let mut out = Vec::new();
    host.spans(text, &mut out);
    out
}

#[test]
fn rust_reads_the_same_with_the_lexer() {
    let text = r##"//! Crate docs.
/// Says hello, `/* not a comment */`.
pub fn greet<'a, F: Fn(u32) -> u32>(person: &'a str, mut count: u32) -> String {
    // A comment with a "quote".
    /* outer /* nested */ still */
    let message = "Hello\nworld, \"quoted\" and \u{1F600}";
    let raw = r#"raw "text" here"#;
    let bytes = b"bytes";
    let c = 'x';
    let total = items.iter().map(|item| item * 2).sum::<u32>();
    if let Some(found) = maybe {}
    message
}

pub struct Point { pub x: f64, y: f64 }
enum Shape { Circle, Rect { width: u32 } }
#[cfg(target_os = "linux")]
const LIMIT: u32 = 3;

#[cfg(test)]
mod tests {
    #[test]
    fn checks() { assert_eq!(greet("data", 1), "data"); }
}
"##;
    let lexed = spans(&&super::super::rust::LEXICAL, text);
    assert!(lexed.len() > 20, "{lexed:?}");
    assert_eq!(lexed, spans(&&super::super::rust::HOST, text));
}

#[test]
fn php_reads_the_same_with_the_lexer() {
    let text = r#"<?php
namespace App\Models;

use Foo\Bar as Baz;

/**
 * A user.
 *
 * @param string $name The name.
 */
final class User
{
    public string $name = 'none';
    const A = 1, B = 2;

    public function greet(int $count, ...$rest): string
    {
        $total = 0; // a comment
        $message = "Hi $name, {$this->name} and \"quoted\"";
        $pattern = '{^\d+\\\\}';
        foreach ($rest as $key => $value) {}
        # another comment
        return <<<EOT
          Hello $who
          EOT;
    }
}
enum Status { case Active; }
require __DIR__ . '/vendor/autoload.php';
"#;
    let lexed = spans(&&super::super::php::LEXICAL, text);
    assert!(lexed.len() > 15, "{lexed:?}");
    assert_eq!(lexed, spans(&&super::super::php::HOST, text));
}

/// A page read as HTML by its tree-sitter host and by the lexer: its text, its comments, the
/// attributes a reader reads, a page's description, and none of its code.
#[test]
fn html_reads_the_same_with_the_lexer() {
    let text = r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta name="description" content="A page about things.">
  <meta charset="utf-8">
  <title>The title</title>
  <style>body { color: red; }</style>
</head>
<body>
  <!-- A comment for the maintainers. -->
  <p class="lead">Fish &amp; chips, and <em>more</em> text&nbsp;here.</p>
  <img src="a.png" alt="A picture of a cat">
  <input placeholder='Your name' type="text">
  <p>Run <code>cargo build</code> first.</p>
  <pre>
  not prose
  </pre>
  <script>const greeting = "hello";</script>
  <p>{{ template.value }} after the template.</p>
</body>
</html>
"#;
    let lexed = spans(&&super::super::html::LEXICAL, text);
    assert!(lexed.len() > 10, "{lexed:?}");
    assert_eq!(lexed, spans(&&super::super::html::HOST, text));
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
    let shown: Vec<String> = spans(&&super::super::php::LEXICAL, text)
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
