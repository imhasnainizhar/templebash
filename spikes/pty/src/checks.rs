//! The checks. Each one spawns a fresh shell and judges the alacritty grid.

use crate::session::*;

fn check_prompt(c: &Candidate) -> Res<String> {
    let (_s, from_env) = start(c, None)?;
    if from_env {
        Ok("prompt row seen".into())
    } else {
        Err("prompt row only after typing PS1=...; the PS1 environment variable was ignored".into())
    }
}

fn check_echo(c: &Candidate) -> Res<String> {
    let mut s = start_ok(c, None)?;
    s.line("echo hello-$((6*7))")?;
    s.wait_row("hello-42", 10)?;
    Ok("row 'hello-42'".into())
}

pub type CheckFn = fn(&Candidate) -> Res<String>;

pub const CHECKS: &[(&str, CheckFn)] = &[("prompt", check_prompt), ("echo", check_echo)];
