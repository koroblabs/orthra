//! A kept parse reads what a whole parse reads, after every edit: seeded random edits made of
//! what opens and closes Markdown's blocks, one at a time and several between two checks.

use lspkit_fuzz::Edits;

use super::Markdown;
use crate::{Host, Span, parsed::Parsed};

/// What the edits are made of: what opens and closes a block, a container, a fence, an HTML
/// block, a link and its definition, and plain words.
const PALETTE: &[&str] = &[
    "\n", "\n\n", "```", "`", "*", "_", "# ", "- ", "1. ", "> ", "    ", "  ", "<!--", "-->",
    "<div>", "</div>", "|", "---", "===", "[x]", "[docs]", "(/u)", "word ", "a", "\t", "---\n",
    "...\n",
];

/// And with definitions written and broken: every check whose window holds one reads whole.
const DEFINING: &[&str] = &[
    "]:",
    "[docs]: /docs",
    "[^1]",
    "[^1]: note",
    "\n",
    "a",
    "[x]",
];

const PAGE: &str = r#"# A title for the page

A first paragraph, with *emphasis* and `code`, that goes on
over a second line and a [link to the docs][docs].

- an item of a list
- another, with a second paragraph

  that is the item's own

> A quote that someone said,
over two lines.

```rust
let code = "not prose";
```

<div>
An HTML block

that ends at the blank line.
</div>

| a table | of cells |
| ------- | -------- |
| one     | two      |

    indented code

Setext heading
==============

The last paragraph, which [docs] links to.

[docs]: https://example.com/docs "The docs"
"#;

fn spans(text: &str) -> Vec<Span> {
    let mut out = Vec::new();
    Markdown.spans(text, &mut out);
    out
}

/// Seeded edits to `text`, checked after every `every` of them, kept and whole; how many checks
/// read a window.
fn sweep(text: &str, palette: &[&str], seed: u64, every: usize) -> usize {
    let mut text = text.to_owned();
    let mut parsed = Parsed::default();
    let mut kept = Vec::new();
    Markdown.spans_reusing(&text, &mut parsed, &mut kept);
    let mut edits = Edits::new(seed, palette).span(3);
    let mut made = Vec::new();
    let mut windows = 0;
    for round in 0..300 {
        let edit = edits.next(&text);
        parsed.edit(&text, edit.range, &edit.insert);
        edit.apply(&mut text);
        made.push(edit.to_string());
        if round % every != 0 {
            continue;
        }
        let before = parsed.markdown.as_ref().map_or(0, |kept| kept.windows);
        let mut kept = Vec::new();
        Markdown.spans_reusing(&text, &mut parsed, &mut kept);
        let after = parsed.markdown.as_ref().map_or(0, |kept| kept.windows);
        windows += after.saturating_sub(before);
        let whole = spans(&text);
        if kept != whole {
            let show = |spans: &[Span]| -> Vec<String> {
                spans
                    .iter()
                    .map(|span| format!("{:?} {:?}", span.range, &text[span.range]))
                    .collect()
            };
            let (kept, whole) = (show(&kept), show(&whole));
            let only_kept: Vec<_> = kept.iter().filter(|s| !whole.contains(s)).collect();
            let only_whole: Vec<_> = whole.iter().filter(|s| !kept.contains(s)).collect();
            panic!(
                "seed {seed}, after the edits {made:?}, kept alone {only_kept:?}, whole alone \
                 {only_whole:?}, the text:\n{text}"
            );
        }
    }
    windows
}

#[test]
fn a_kept_parse_of_markdown_is_a_whole_one_after_every_edit() {
    let mut windows = 0;
    for seed in 1..=24 {
        windows += sweep(PAGE, PALETTE, seed, 1);
        windows += sweep(PAGE, PALETTE, seed + 100, 3);
    }
    // The windows were read: a sweep that fell back to whole parses would test nothing.
    assert!(windows > 1000, "{windows} checks read a window");
}

#[test]
fn a_kept_parse_of_markdown_whose_definitions_change_is_a_whole_one() {
    for seed in 1..=12 {
        sweep(PAGE, DEFINING, seed, 1);
        sweep(PAGE, DEFINING, seed + 100, 3);
    }
}

/// A keystroke in the middle of a long page reads a window, and the window is short.
#[test]
fn a_keystroke_reads_a_window_around_it() {
    let paragraph = "A paragraph of plain words that a person wrote.\n\n";
    let mut text = paragraph.repeat(200);
    let mut parsed = Parsed::default();
    let mut out = Vec::new();
    Markdown.spans_reusing(&text, &mut parsed, &mut out);
    let at = paragraph.len() * 100 + 2;
    let range = orthra_text::TextRange::empty(orthra_text::TextSize::try_from(at).unwrap());
    parsed.edit(&text, range, "x");
    text.insert(at, 'x');
    out.clear();
    Markdown.spans_reusing(&text, &mut parsed, &mut out);
    assert_eq!(out, spans(&text));
    let kept = parsed
        .markdown
        .as_ref()
        .expect("a page with no footnote is kept");
    assert_eq!(kept.windows, 1);
}
