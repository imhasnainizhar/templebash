//! templebash: a terminal drawn as text.

// No console window beside the terminal on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod chrome;
mod keys;
mod menu_window;
mod platform;
mod report;
mod settings_window;
mod setup;
mod terminal;
mod window;

use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args_os().skip(1).any(|a| a == "--version") {
        // There may be nothing to print to; that is not an error.
        let _ = writeln!(
            std::io::stdout(),
            "templebash {}",
            env!("CARGO_PKG_VERSION")
        );
        return ExitCode::SUCCESS;
    }
    report::log_start_up_panics();
    app::run()
}
