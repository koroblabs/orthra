//! The lexer reads a language as its tree-sitter host does, while both engines exist: the same
//! spans on the same text, whatever each engine finds them with.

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
    let text = r#"<p>Some text the page shows.</p>
<?php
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
?>
<p>More text.</p>
"#;
    let lexed = spans(&&super::super::php::LEXICAL, text);
    assert!(lexed.len() > 15, "{lexed:?}");
    assert_eq!(lexed, spans(&&super::super::php::HOST, text));
}
