//! `orthra spans [--engine lex] <file>`: each span the file's host finds, with its kind and text,
//! one a line. What tells where two engines read a file differently, and what a language's rules
//! are written against.

use std::{fs, path::Path, process::ExitCode};

use orthra_project::Config;

use crate::out::say;

pub(crate) fn run(args: &[String]) -> ExitCode {
    let lexer = args
        .windows(2)
        .any(|pair| pair[0] == "--engine" && pair[1] == "lex");
    let Some(file) = args.last().filter(|file| !file.starts_with('-')) else {
        eprintln!("usage: orthra spans [--engine lex] <file>");
        return ExitCode::from(2);
    };
    let config = Config::builtin(Path::new("."));
    let mut engine = match config.engine() {
        Ok(engine) => engine,
        Err(err) => {
            eprintln!("orthra: {err}");
            return ExitCode::from(2);
        }
    };
    if lexer {
        engine.read_by_lexer();
    }
    let Ok(text) = fs::read_to_string(file) else {
        eprintln!("orthra: {file}: not readable as UTF-8");
        return ExitCode::from(2);
    };
    let Some(language) = engine.language_for_path(file).map(str::to_owned) else {
        eprintln!("orthra: {file}: no host claims this file");
        return ExitCode::from(2);
    };
    for (range, kind) in engine.spans(&language, &text) {
        say!(
            "{:?} {:?} {:?}",
            u32::from(range.start()),
            kind,
            &text[range]
        );
    }
    ExitCode::SUCCESS
}
