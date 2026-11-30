//! Markdown: the text of paragraphs, headings, lists, tables and link labels is prose. Inline code
//! is code, held to known typos as it is between backticks in a comment. Fenced and indented code,
//! HTML, front matter and link destinations are not read.
//!
//! The parser is pulldown-cmark, not tree-sitter-md: they extract the same prose, and tree-sitter-md
//! costs forty times as much (`docs/01-architecture.md` §3).
//!
//! **An open document is parsed again only around its edits** ([`Kept`]). A paragraph or a heading
//! at the top level, at a line's first column after a blank line, begins with no state of what
//! came before it: no container is open, no line can continue one, and no block is unclosed. A
//! parse from one reads what the whole parse reads from there, given the document's link
//! definitions, which are global and handed to it. So a keystroke reads a window: from the last
//! such start before the edit to the first one after it where the new parse is clean as well, and
//! keeps the spans on either side. pulldown-cmark reads its whole input in a first pass, so the
//! window is what it is handed, not where it stops. On phrost's `08-types.md`, 345 KB, the parse
//! took 2.5 ms a keystroke (2026-11-30).

use orthra_text::{TextRange, TextSize};
use pulldown_cmark::{
    BrokenLink, CodeBlockKind, CowStr, Event, LinkType, Options, Parser, Tag, TagEnd,
};
use rustc_hash::FxHashSet;

use crate::{Conventions, Host, Span, SpanKind, parsed::Parsed};

#[cfg(test)]
mod tests;

#[derive(Debug)]
pub struct Markdown;

impl Host for Markdown {
    fn id(&self) -> &'static str {
        "markdown"
    }

    fn language_ids(&self) -> &'static [&'static str] {
        &["markdown"]
    }

    fn file_names(&self) -> &'static [&'static str] {
        &[]
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["md", "markdown", "mdx"]
    }

    fn conventions(&self) -> Conventions {
        Conventions {
            block_comment: Some(("<!--", "-->")),
            ..Conventions::default()
        }
    }

    fn spans(&self, text: &str, out: &mut Vec<Span>) {
        out.extend(Read::whole(text).spans);
    }

    fn spans_reusing(&self, text: &str, parsed: &mut Parsed, out: &mut Vec<Span>) {
        parsed.kept = None;
        parsed.lexed = None;
        let kept = parsed
            .markdown
            .take()
            .filter(|kept| kept.len == text.len())
            .and_then(|mut kept| kept.update(text).then_some(kept))
            .unwrap_or_else(|| Kept::of(text));
        out.extend_from_slice(&kept.spans);
        parsed.markdown = kept.keepable.then_some(kept);
    }
}

/// Front matter is read by [`front_matter`], and not by pulldown-cmark's YAML metadata blocks,
/// which it reads at any block's start up to any later `---`: a `---` typed far down a page made
/// the text since an earlier one front matter, and no window can see that. Only the text's start
/// holds front matter, in Jekyll, Hugo and every site that reads it.
fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
}

/// Where the front matter at the start of `text` ends, at the start of the line after its close;
/// 0 for none. As pulldown-cmark reads a YAML metadata block: a line of `---`, a line that is not
/// blank and does not close it, and a line of `---` or `...` that does.
fn front_matter(text: &str) -> usize {
    let bytes = text.as_bytes();
    let line_end =
        |from: usize| memchr::memchr(b'\n', &bytes[from..]).map_or(bytes.len(), |i| from + i + 1);
    let closes = |line: &[u8]| {
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let marks = line
            .strip_prefix(b"---")
            .or_else(|| line.strip_prefix(b"..."));
        marks.is_some_and(|rest| rest.iter().all(|b| *b == b' '))
    };
    let first = line_end(0);
    let opens = bytes.starts_with(b"---") && bytes[3..first].iter().all(u8::is_ascii_whitespace);
    if !opens || first == bytes.len() {
        return 0;
    }
    let second = line_end(first);
    let blank = bytes[first..second].iter().all(u8::is_ascii_whitespace);
    if blank || closes(&bytes[first..second]) {
        return 0;
    }
    let mut at = second;
    while at < bytes.len() {
        let next = line_end(at);
        if closes(&bytes[at..next]) {
            return next;
        }
        at = next;
    }
    0
}

fn size(at: usize) -> TextSize {
    TextSize::try_from(at).expect("a document under 4 GiB")
}

/// What a parse read of a text, or of a window of one from `base` on.
#[derive(Default)]
struct Read {
    spans: Vec<Span>,
    /// Where a paragraph or a heading opens with no state of what came before: see the module's
    /// doc.
    starts: Vec<usize>,
    /// The furthest a fence or an HTML block reached: one that reached a window's end may be one
    /// the window cut short, unclosed, which would go on past it. Nothing else goes on past a blank
    /// line into a line at the first column: a list, a quote or a paragraph ends there, though
    /// its range holds the blank lines after it.
    reached: usize,
    /// Whether a footnote definition was read: footnote references depend on them, and the
    /// callback has no say in them.
    footnotes: bool,
    /// The bytes the reference links' destinations and titles copy, which pulldown-cmark limits.
    expansion: usize,
    /// Whether the callback was asked about a label it could not answer exactly: not ASCII.
    unsure: bool,
    /// The document's link definitions, lower-cased, for a whole parse that keeps them; whether
    /// every label was ASCII; and the most a definition copies.
    labels: FxHashSet<Box<str>>,
    ascii: bool,
    longest: usize,
    /// Where each definition the text holds is, and its label, lower-cased.
    definitions: Vec<(usize, Box<str>)>,
}

impl Read {
    /// The whole of `text`.
    fn whole(text: &str) -> Read {
        Read::from_start(text, false)
    }

    /// The whole of `text`, its front matter read past: where it ends begins with no state.
    fn from_start(text: &str, keep: bool) -> Read {
        let front = front_matter(text);
        let mut read = Read::window(&text[front..], front, None, keep);
        if front > 0 && read.starts.first() != Some(&front) {
            read.starts.insert(0, front);
        }
        read.reached += front;
        read
    }

    /// `text`, which starts at `base` in its document, its broken references resolved against
    /// `labels`, the document's link definitions, lower-cased, when it is a window of one; with
    /// its own definitions when `keep`.
    fn window(text: &str, base: usize, labels: Option<&FxHashSet<Box<str>>>, keep: bool) -> Read {
        let mut read = Read::default();
        let unsure = std::cell::Cell::new(false);
        let callback = |link: BrokenLink<'_>| {
            let labels = labels?;
            if !link.reference.is_ascii() {
                unsure.set(true);
                return None;
            }
            labels
                .contains(link.reference.to_ascii_lowercase().as_str())
                .then_some((CowStr::Borrowed(""), CowStr::Borrowed("")))
        };
        let parser = Parser::new_with_broken_link_callback(text, options(), Some(callback));
        let (mut depth, mut not_prose) = (0usize, 0usize);
        // A fence is open: its end is what `reached` minds.
        let mut fenced = None;
        let mut events = parser.into_offset_iter();
        for (event, range) in events.by_ref() {
            match event {
                Event::Start(tag) => {
                    if depth == 0
                        && matches!(tag, Tag::Paragraph | Tag::Heading { .. })
                        && opens_clean(text, range.start)
                    {
                        read.starts.push(base + range.start);
                    }
                    match &tag {
                        Tag::CodeBlock(kind) => {
                            not_prose += 1;
                            if matches!(kind, CodeBlockKind::Fenced(_)) {
                                fenced = Some(());
                            }
                        }
                        Tag::HtmlBlock | Tag::MetadataBlock(_) => not_prose += 1,
                        Tag::FootnoteDefinition(_) => read.footnotes = true,
                        Tag::Link {
                            link_type,
                            dest_url,
                            title,
                            ..
                        }
                        | Tag::Image {
                            link_type,
                            dest_url,
                            title,
                            ..
                        } if copies(*link_type) => read.expansion += dest_url.len() + title.len(),
                        _ => {}
                    }
                    depth += 1;
                }
                Event::End(end) => {
                    depth = depth.saturating_sub(1);
                    if matches!(
                        end,
                        TagEnd::CodeBlock | TagEnd::HtmlBlock | TagEnd::MetadataBlock(_)
                    ) {
                        not_prose = not_prose.saturating_sub(1);
                    }
                    if fenced.take().is_some() || end == TagEnd::HtmlBlock {
                        read.reached = read.reached.max(range.end);
                    }
                }
                Event::Text(_) if not_prose == 0 => read.spans.push(Span {
                    range: TextRange::new(size(base + range.start), size(base + range.end)),
                    kind: SpanKind::Prose,
                }),
                Event::Code(_) if not_prose == 0 => read.spans.push(Span {
                    range: TextRange::new(size(base + range.start), size(base + range.end)),
                    kind: SpanKind::Value,
                }),
                _ => {}
            }
        }
        read.unsure = unsure.get();
        read.ascii = true;
        for (label, definition) in events.reference_definitions().iter() {
            let lower = label.to_ascii_lowercase().into_boxed_str();
            read.definitions
                .push((base + definition.span.start, lower.clone()));
            if keep {
                read.ascii &= label.is_ascii();
                let title = definition.title.as_ref().map_or(0, |title| title.len());
                read.longest = read.longest.max(definition.dest.len() + title);
                read.labels.insert(lower);
            }
        }
        read.definitions.sort_unstable();
        read
    }
}

/// Whether a link of this type copies its definition's destination and title, which counts
/// toward pulldown-cmark's limit of what links may copy.
fn copies(link_type: LinkType) -> bool {
    matches!(
        link_type,
        LinkType::Reference | LinkType::Collapsed | LinkType::Shortcut
    )
}

/// Whether a block at `at` of `text` opens at a line's first column, after a blank line or at the
/// text's start.
fn opens_clean(text: &str, at: usize) -> bool {
    if at == 0 {
        return true;
    }
    let bytes = text.as_bytes();
    if bytes[at - 1] != b'\n' {
        return false;
    }
    let line_end = at - 1;
    bytes[line_start(text, line_end)..line_end]
        .iter()
        .all(|b| matches!(b, b' ' | b'\t' | b'\r'))
}

fn memrchr_newline(bytes: &[u8]) -> Option<usize> {
    memchr::memrchr(b'\n', bytes)
}

/// What a parse of an open document keeps for the next one, told of every edit since.
#[derive(Debug)]
pub(crate) struct Kept {
    /// The length of the text, once the edits told since are applied.
    len: usize,
    spans: Vec<Span>,
    starts: Vec<usize>,
    /// Where each link definition is, and its label, lower-cased: a window whose definitions name
    /// other labels than it held is read again whole, as its definitions are everybody's.
    defining: Vec<(usize, Box<str>)>,
    /// The document's link definitions, lower-cased: all ASCII, or the document is not kept.
    labels: FxHashSet<Box<str>>,
    /// What the edits since wrote, in the text as it is now.
    dirty: Option<(usize, usize)>,
    /// What the reference links copied at the last whole parse, the most one definition copies,
    /// and the limit: a window cannot tell what links typed since copy, so the bytes written since
    /// are taken for links of the longest definition, and a document that could reach the limit
    /// is read whole again.
    expansion: usize,
    longest: usize,
    limit: usize,
    written: usize,
    /// Whether the document can be read again by windows at all: no footnote definition, its
    /// labels ASCII.
    keepable: bool,
    /// How many checks read a window rather than the whole, for the tests.
    #[cfg_attr(not(test), allow(dead_code))]
    windows: usize,
}

impl Kept {
    /// A whole parse of `text`.
    fn of(text: &str) -> Kept {
        let read = Read::from_start(text, true);
        Kept {
            len: text.len(),
            defining: read.definitions.clone(),
            spans: read.spans,
            starts: read.starts,
            labels: read.labels,
            dirty: None,
            expansion: read.expansion,
            longest: read.longest,
            limit: text.len().max(100_000),
            written: 0,
            keepable: read.ascii && !read.footnotes,
            windows: 0,
        }
    }

    /// `range` of the text is about to become `inserted` bytes.
    pub(crate) fn edit(&mut self, range: TextRange, inserted: usize) {
        let (start, end) = (usize::from(range.start()), usize::from(range.end()));
        let new_end = start + inserted;
        let moved = |at: usize| {
            if at > end {
                at - (end - start) + inserted
            } else {
                at
            }
        };
        self.spans.retain_mut(|span| {
            let (from, to) = (
                usize::from(span.range.start()),
                usize::from(span.range.end()),
            );
            if to < start {
                true
            } else if from > end {
                span.range = TextRange::new(size(moved(from)), size(moved(to)));
                true
            } else {
                false
            }
        });
        self.starts.retain_mut(|at| {
            if (start..=end).contains(at) {
                return false;
            }
            *at = moved(*at);
            true
        });
        // A definition the edit wrote over is still the window's to read again.
        for (at, _) in &mut self.defining {
            *at = if *at >= start && *at <= end {
                start
            } else {
                moved(*at)
            };
        }
        self.dirty = Some(match self.dirty {
            None => (start, new_end),
            Some((from, to)) => {
                let mapped = |at: usize| {
                    if at > end {
                        at - (end - start) + inserted
                    } else {
                        at.min(start)
                    }
                };
                (mapped(from).min(start), mapped(to).max(new_end))
            }
        });
        self.len = self.len - (end - start) + inserted;
        self.written += inserted;
    }

    /// The spans of `text` read again around the edits; `false` when it must be read whole.
    fn update(&mut self, text: &str) -> bool {
        let Some((from, to)) = self.dirty else {
            return true;
        };
        // Every byte written since may be a reference link copying the longest definition.
        let could_copy = self.expansion + (self.written / 3 + 1) * self.longest;
        if could_copy >= self.limit {
            return false;
        }
        let first = self.starts.partition_point(|at| *at <= from);
        let start = first.checked_sub(1).map_or(0, |i| self.starts[i]);
        // From the text's start, front matter may open or close: read whole.
        if start == 0 {
            return false;
        }
        let after = self.starts.partition_point(|at| *at <= to);
        // The window ends at an old start past the edits where the new parse is clean too:
        // tried at the first, then further out, and at the text's end last.
        let mut step = 1;
        let mut next = after;
        loop {
            let end = self.starts.get(next).copied().unwrap_or(text.len());
            let window = &text[start..end];
            let read = Read::window(window, start, Some(&self.labels), false);
            if read.footnotes || read.unsure {
                return false;
            }
            // The window defines the labels it defined: the document's links resolve as they did.
            let held = self.defining.partition_point(|(at, _)| *at < start)
                ..self.defining.partition_point(|(at, _)| *at < end);
            let mut were: Vec<&str> = self.defining[held.clone()]
                .iter()
                .map(|(_, label)| &**label)
                .collect();
            let mut are: Vec<&str> = read.definitions.iter().map(|(_, label)| &**label).collect();
            were.sort_unstable();
            are.sort_unstable();
            if were != are {
                return false;
            }
            // Clean: the new text opens a block there as the old did, after a blank line that
            // every block of the window ended before. A line typed into that blank one, or a
            // fence left open, reaches it.
            let clean = end == text.len()
                || opens_clean(text, end) && start + read.reached <= line_start(text, end - 1);
            if clean {
                self.splice(start, end, read, held);
                self.windows += 1;
                return true;
            }
            next += step;
            step *= 2;
            if next >= self.starts.len() {
                next = self.starts.len();
            }
        }
    }

    /// The spans and starts of `start..end` replaced by what `read` read there.
    fn splice(&mut self, start: usize, end: usize, read: Read, held: std::ops::Range<usize>) {
        self.defining.splice(held, read.definitions);
        let (from, to) = (size(start), size(end));
        let before = self.spans.partition_point(|span| span.range.start() < from);
        let past = self.spans.partition_point(|span| span.range.start() < to);
        self.spans.splice(before..past, read.spans);
        let before = self.starts.partition_point(|at| *at < start);
        let past = self.starts.partition_point(|at| *at < end);
        self.starts.splice(before..past, read.starts);
        self.dirty = None;
    }
}

/// Where the line holding `at` starts.
fn line_start(text: &str, at: usize) -> usize {
    memrchr_newline(&text.as_bytes()[..at]).map_or(0, |i| i + 1)
}
