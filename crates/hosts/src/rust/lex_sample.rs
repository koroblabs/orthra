//! Crate docs.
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
