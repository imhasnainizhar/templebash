//! templebash: a terminal drawn as text.

// No console window beside the terminal on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod chrome;
mod egui_layer;
mod keys;
mod menu_window;
mod platform;
mod report;
mod settings_window;
mod setup;
mod terminal;
mod window;

use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

const HELP: &str = "\
A terminal drawn as text.

Usage: templebash [--help | --version]

  --help, -h  show this
  --version   show the version";

/// What to print instead of opening a window.
fn text_for(arguments: impl Iterator<Item = OsString>) -> Option<String> {
    let version = concat!("templebash ", env!("CARGO_PKG_VERSION"));
    for argument in arguments {
        if argument == "--version" {
            return Some(version.to_owned());
        }
        if argument == "--help" || argument == "-h" {
            return Some(format!("{version}\n{HELP}"));
        }
    }
    None
}

fn main() -> ExitCode {
    if let Some(text) = text_for(std::env::args_os().skip(1)) {
        // There may be nothing to print to; that is not an error.
        let _ = writeln!(std::io::stdout(), "{text}");
        return ExitCode::SUCCESS;
    }
    report::log_start_up_panics();
    app::run()
}
