//! What the binary prints on stdout, and what it does when nobody is reading any more.
//!
//! A reader may go away before the end: `orthra check . | head` closes the pipe after ten lines.
//! A C program is ended by SIGPIPE then; Rust ignores the signal, so the next write fails, and
//! `println!` panics on the failure with a message and a backtrace hint on stderr. [`say!`] ends
//! the process quietly instead, with 141, the status a shell gives a program SIGPIPE ended, as
//! `grep` under `head` has. Any other failure to write is said on stderr, with status 2.

use std::{
    fmt,
    io::{self, Write as _},
};

/// `println!`, except that a reader gone away ends the process quietly (the module's comment).
macro_rules! say {
    ($($arg:tt)*) => {
        $crate::out::line(format_args!($($arg)*))
    };
}
pub(crate) use say;

/// `args` and a line break on stdout.
pub(crate) fn line(args: fmt::Arguments<'_>) {
    let mut out = io::stdout().lock();
    if let Err(err) = out.write_fmt(args).and_then(|()| out.write_all(b"\n")) {
        failed(&err);
    }
}

/// `args` on stdout, as they are: `print!`, with [`say!`]'s ending.
pub(crate) fn text(args: fmt::Arguments<'_>) {
    if let Err(err) = io::stdout().lock().write_fmt(args) {
        failed(&err);
    }
}

/// The end of a process that could not write what it was asked for.
fn failed(err: &io::Error) -> ! {
    if err.kind() == io::ErrorKind::BrokenPipe {
        std::process::exit(141);
    }
    eprintln!("orthra: stdout: {err}");
    std::process::exit(2);
}
