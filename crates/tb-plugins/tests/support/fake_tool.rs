//! Stands in for `claude` and `codex`. The files beside it, named after it, script it.

use std::io::Write;
use std::{env, fs, thread, time::Duration};

fn main() {
    let exe = env::current_exe().unwrap();
    let file = |ext: &str| exe.with_extension(ext);
    let args: Vec<String> = env::args().skip(1).collect();

    if args == ["outlive"] {
        thread::sleep(Duration::from_secs(3));
        fs::write(file("survived"), "").unwrap();
        return;
    }
    let mut calls = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file("calls"))
        .unwrap();
    writeln!(calls, "{}", args.join(" ")).unwrap();

    if file("slow").exists() {
        // A launcher's child, which holds the pipes and would finish the job alone.
        std::process::Command::new(&exe)
            .arg("outlive")
            .status()
            .unwrap();
        return;
    }
    if args == ["plugin", "list", "--json"] {
        // `off` is the list once the config next to the tool turns the plugin off.
        let config = fs::read_to_string(exe.with_file_name("config.toml")).unwrap_or_default();
        let off = file("off").exists() && config.contains("enabled = false");
        print!("{}", fs::read_to_string(file(if off { "off" } else { "list" })).unwrap());
    } else if let Ok(error) = fs::read_to_string(file("fail")) {
        eprintln!("{error}");
        std::process::exit(1);
    } else {
        // The change takes effect, if the test says it does.
        let _ = fs::rename(file("next"), file("list"));
    }
}
