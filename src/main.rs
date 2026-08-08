//! Binary entry point. Everything of substance lives in the library so that
//! the interactive flow is reachable from the integration tests.

use std::io::{self, Write};
use std::process::ExitCode;

use rust_school_ms::app;
use rust_school_ms::cli::Term;
use rust_school_ms::errors::AppError;
use rust_school_ms::registry::Registry;

fn main() -> ExitCode {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut term = Term::new(stdin.lock(), stdout.lock());
    let mut registry = Registry::new();

    match app::gate(&mut term, &mut registry) {
        Ok(()) => ExitCode::SUCCESS,
        // Ctrl-D, or piped input running out, is an ordinary way to leave.
        Err(AppError::InputClosed) => {
            let mut out = io::stdout();
            let _ = writeln!(out, "\nInput closed — goodbye.");
            ExitCode::SUCCESS
        }
        Err(e) => {
            let mut out = io::stdout();
            let _ = writeln!(out, "\nStopped: {e}");
            ExitCode::FAILURE
        }
    }
}
