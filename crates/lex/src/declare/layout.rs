//! Haskell's layout, for `ends = "layout"`: a block's statements begin at its column, the column
//! of the first word after one of `layout`; a line indented further goes on with the statement it
//! is in, one at a block's column begins the block's next, and one left of it ends the block. A
//! block whose first word is no further right than the block around it is empty, as the report's
//! layout algorithm has it: `module Main where` and then the file at its first column.
//!
//! A block a statement of `methods` opens, `instance Show Color where`, holds somebody's methods.

use orthra_text::TextSize;

/// What the statements of a block are: somebody's methods, and whether their signatures name
/// them, a class's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Context {
    pub(super) methods: bool,
    pub(super) signatures: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Layout {
    /// The open blocks, innermost last.
    blocks: Vec<Block>,
    /// A keyword of `layout` was read: the next word's column opens a block of this context.
    opening: Option<Context>,
    /// Where the line being read starts.
    line_start: TextSize,
}

/// What a line does to the statement before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// It begins the next: it is at its block's column.
    Begins,
    /// It goes on with it, indented further.
    Continues,
    /// It closed a block and goes on with the statement around the block, which was not read:
    /// `| otherwise = do` after a `do` block's lines.
    Resumes,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Block {
    column: u32,
    /// The brackets it is in: a `do` inside `(\x -> do ...)` ends with them.
    depth: u32,
    context: Context,
}

impl Layout {
    /// A line starting at `line_start`, its first word `column` in: what it does to the
    /// statement before. A block left of it is closed.
    pub(super) fn line(&mut self, line_start: TextSize, column: u32) -> Line {
        self.line_start = line_start;
        // `where` and then a newline: the block opens at the next word, the statement goes on.
        if self.opening.is_some() {
            return Line::Continues;
        }
        let mut closed = false;
        while self
            .blocks
            .last()
            .is_some_and(|block| block.column > column)
        {
            self.blocks.pop();
            closed = true;
        }
        let begins = self
            .blocks
            .last()
            .map_or(column == 0, |block| block.column == column);
        match (begins, closed) {
            (true, _) => Line::Begins,
            (false, true) => Line::Resumes,
            (false, false) => Line::Continues,
        }
    }

    /// A keyword of `layout`: the next word opens a block of `context`.
    pub(super) fn open(&mut self, context: Context) {
        self.opening = Some(context);
    }

    /// Whether a block waits for its first word to open.
    pub(super) fn opening(&self) -> bool {
        self.opening.is_some()
    }

    /// A word at `start`, inside `depth` brackets: whether it opened a block, whose statements
    /// it begins.
    pub(super) fn word(&mut self, start: TextSize, depth: u32) -> bool {
        let Some(context) = self.opening.take() else {
            return false;
        };
        let column = u32::from(start.checked_sub(self.line_start).unwrap_or_default());
        let around = self.blocks.last().map_or(0, |block| block.column);
        if column <= around {
            return false;
        }
        self.blocks.push(Block {
            column,
            depth,
            context,
        });
        true
    }

    /// A bracket closed, back at `depth`: the blocks opened inside it are closed.
    pub(super) fn close(&mut self, depth: u32) {
        while self.blocks.last().is_some_and(|block| block.depth > depth) {
            self.blocks.pop();
        }
    }

    /// What the statements of the innermost block are.
    pub(super) fn context(&self) -> Context {
        self.blocks
            .last()
            .map_or_else(Context::default, |block| block.context)
    }

    /// The text from `from` on moved by `delta`.
    pub(super) fn shift(&mut self, from: TextSize, delta: i64) {
        if self.line_start >= from {
            self.line_start = TextSize::new((i64::from(u32::from(self.line_start)) + delta) as u32);
        }
    }
}
