//! Stands in for `codex` in the catalog tests. It answers a command from the file beside it
//! named after that command's words, and notes every command in `calls`.

use std::io::Write;
use std::{env, fs};

fn main() {
    let exe = env::current_exe().unwrap();
    let words: Vec<String> = env::args().skip(1).filter(|a| a != "--json").collect();
    let mut calls = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(exe.with_file_name("calls"))
        .unwrap();
    writeln!(calls, "{}", words.join(" ")).unwrap();
    let answer = fs::read_to_string(exe.with_file_name(words.join("-")));
    print!("{}", answer.unwrap_or_default());
}
