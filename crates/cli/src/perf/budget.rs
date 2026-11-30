//! The budgets. This file is the source of truth for them; `CLAUDE.md` §3 quotes it.
//!
//! Each is a ceiling a change must stay under, measured by `orthra perf` on real files, not a
//! target to aim at. Most were set before anything was measured, and say so: a measurement that
//! sits far under one is a reason to lower it, and the headroom is the point.

use lspkit_perf::Budget;

pub(crate) const BUDGETS: &[Budget] = &[
    // Most of `initialize` → first diagnostics: reading the built-in packs.
    Budget::ms("pack load", 100.0),
    // The first document of a language: every language's rules read, once per process, since a
    // region of one is another's, the page around PHP, and the language's first check. The
    // slowest language's, the first. Measured on 2026-11-30, the VM: 7 to 16 ms on the zero
    // corpus's projects; with tree-sitter's grammars and queries a language's took up to 50, and
    // Julia's 87.
    Budget::ms("language load, slowest", 30.0),
    // A 2 000-line file opened with an empty verdict cache, its language already loaded.
    Budget::ms("check per 2 000 lines, cold", 10.0),
    // A letter typed in the middle of an open document, checked again with what its last check
    // kept, the verdicts warm: one keystroke a file, and the p95 over the files. The target was
    // always per keystroke (`CLAUDE.md` §3: "diagnostics after one keystroke"). Until 2026-11-06
    // this row was the keystrokes' total per 2 000 lines, which multiplies a small file's fixed
    // cost: 55 µs a keystroke in starter workflows' 34-line files read as 3.3 ms, over, and a
    // 4 000-line file's slow keystroke hid among the small ones. The per-lines figure is still
    // printed. Before 2026-11-05 the row was a whole second check of each file.
    Budget::ms("keystroke p95", 2.0),
    // One word's suggestions, for one code action.
    Budget::ms("suggest p95", 15.0),
    Budget::mb("RSS after the run", 40.0),
];
