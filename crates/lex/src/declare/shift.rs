//! A declarer's state moved past an edit: the positions it holds of text after the edit's end move
//! with that text, and the ones before stay. What an incremental scan does to a point it kept after
//! the edit, so that a scan resumed from that point holds the text where it now is.

use orthra_text::{TextRange, TextSize};

use super::{Declarer, Last, typed::Typed};

/// `range` moved by `delta` if it starts at or after `from`.
pub(crate) fn shifted(range: TextRange, from: TextSize, delta: i64) -> TextRange {
    if range.start() < from {
        return range;
    }
    let start = i64::from(u32::from(range.start())) + delta;
    TextRange::at(
        TextSize::new(u32::try_from(start).unwrap_or(0)),
        range.len(),
    )
}

impl Declarer<'_> {
    /// Its positions at or after `from` moved by `delta`.
    pub(crate) fn shift(&mut self, from: TextSize, delta: i64) {
        let moved = |range: &mut TextRange| *range = shifted(*range, from, delta);
        if let Some(held) = &mut self.held {
            moved(held);
        }
        if let super::Form::Named(range) = &mut self.form {
            moved(range);
        }
        if let Some((range, _, _)) = &mut self.qualifier {
            moved(range);
        }
        if let Some(member) = &mut self.member {
            moved(&mut member.range);
        }
        for range in self.keys.iter_mut().flatten() {
            moved(range);
        }
        if let Some(closed) = &mut self.closed {
            closed.names.iter_mut().for_each(moved);
        }
        for frame in self.frames.iter_mut().chain(self.lists.iter_mut()) {
            if let Some(tentative) = &mut frame.tentative {
                tentative.names.iter_mut().for_each(moved);
            }
        }
        if let Last::Word { range, .. } = &mut self.last {
            moved(range);
        }
        if let Some(typed) = &mut self.typed {
            typed.shift(from, delta);
        }
        if let Some(statement) = &mut self.statement {
            statement.ranges_mut().for_each(moved);
        }
        if let Some(layout) = &mut self.layout {
            layout.shift(from, delta);
        }
        for waiting in &mut self.waiting {
            if let Some(name) = &mut waiting.name {
                moved(name);
            }
        }
    }
}

impl Typed {
    pub(crate) fn shift(&mut self, from: TextSize, delta: i64) {
        for (range, _) in self.ranges_mut() {
            *range = shifted(*range, from, delta);
        }
    }
}
