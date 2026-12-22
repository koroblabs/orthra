//! What the client shows of an open document, moved by every edit since it was published, so that a
//! finding goes the moment its word is changed.
//!
//! A change's findings are published once the buffer is quiet, so that no half-typed word is told
//! (`lspkit_runtime::quiet`). A word just corrected waited as long to lose its underline, 300 ms in
//! which the editor says the fix did not work. Only the findings an edit reached go at once. One
//! that went for another reason waits like a new one: a quote just opened makes a string of the rest
//! of the file, and its findings would go and come back with the closing one.
//!
//! No check runs for it, and nothing is decided by it: what is published once the buffer is quiet is
//! the text's findings, whatever was shown before (`CLAUDE.md` §1.2).

use orthra_engine::Finding;
use orthra_text::{TextRange, TextSize};

#[cfg(test)]
mod tests;

/// The findings last published for a document, where they are in its text as it is now.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    findings: Vec<Finding>,
    /// An edit reached one since the client was last told.
    gone: bool,
}

impl Shown {
    pub(crate) fn publish(&mut self, findings: Vec<Finding>) {
        self.findings = findings;
        self.gone = false;
    }

    /// Forgets what is shown: where it is now is not known, and it stays until the next check.
    pub(crate) fn forget(&mut self) {
        *self = Shown::default();
    }

    /// What is left to show when an edit took a finding since this was last asked.
    pub(crate) fn left(&mut self) -> Option<&[Finding]> {
        std::mem::take(&mut self.gone).then_some(self.findings.as_slice())
    }

    /// Tells it that `range` of `before` is replaced by `inserted`.
    pub(crate) fn edit(&mut self, before: &str, range: TextRange, inserted: &str) {
        if self.findings.is_empty() || range.is_empty() && inserted.is_empty() {
            return;
        }
        let reached = |finding: &Finding| Self::reaches(finding.range, before, range, inserted);
        // An edit that writes the word again has moved it, or left it alone: a formatter replaces
        // a whole file so. Where it is now is the next check's to say.
        if self
            .findings
            .iter()
            .any(|finding| reached(finding) && inserted.contains(&before[finding.range]))
        {
            self.forget();
            return;
        }
        let shown = self.findings.len();
        self.findings.retain(|finding| !reached(finding));
        self.gone |= self.findings.len() < shown;
        for finding in &mut self.findings {
            let start = finding.range.start();
            if start >= range.end() {
                // `start >= range.end() >= range.len()`, so this cannot wrap.
                let start = start - range.len() + TextSize::of(inserted);
                finding.range = TextRange::at(start, finding.range.len());
            }
            // The run it was cut from may have been edited beside it, and nothing shown reads it:
            // an action asks a check of its own.
            finding.run = finding.range;
        }
    }

    /// Whether the edit changes the word at `word`: writes in it, or a letter against either end.
    fn reaches(word: TextRange, before: &str, range: TextRange, inserted: &str) -> bool {
        if range.start() < word.end() && word.start() < range.end() {
            return true;
        }
        let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        if range.end() == word.start() {
            let kept = &before[..range.start().into()];
            letter(inserted.chars().next_back().or(kept.chars().next_back()))
        } else if range.start() == word.end() {
            let kept = &before[range.end().into()..];
            letter(inserted.chars().next().or(kept.chars().next()))
        } else {
            false
        }
    }
}
