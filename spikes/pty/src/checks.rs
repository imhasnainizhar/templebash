//! The checks. Each one spawns a fresh shell and judges the alacritty grid.

use std::time::{Duration, Instant};

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::vte::ansi::{Color, NamedColor};
use portable_pty::PtySize;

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

fn check_colour(c: &Candidate) -> Res<String> {
    let mut s = start_ok(c, None)?;
    s.line(r"printf '\033[31mRED\033[0m\n'")?;
    s.wait_row("RED", 10)?;
    let line = rows(&s.term)
        .into_iter()
        .find(|(_, r)| r == "RED")
        .map(|(l, _)| l)
        .ok_or("row gone")?;
    let mut seen = Vec::new();
    for col in 0..3 {
        seen.push(s.term.grid()[Line(line)][Column(col)].fg);
    }
    let red = |f: &Color| matches!(f, Color::Named(NamedColor::Red) | Color::Indexed(1));
    if seen.iter().all(red) {
        Ok(format!("fg of R,E,D = {:?}", seen[0]))
    } else {
        Err(format!("fg of R,E,D = {seen:?}, expected red"))
    }
}

fn check_unicode(c: &Candidate) -> Res<String> {
    let mut s = start_ok(c, None)?;
    s.line(r"printf 'caf\303\251 \344\275\240\345\245\275 \360\237\230\200\n'")?;
    s.wait_row("café 你好 😀", 10)?;
    let (line, _) = rows(&s.term)
        .into_iter()
        .find(|(_, r)| r == "café 你好 😀")
        .ok_or("row gone")?;
    // wide flags: find the 你 cell
    let grid = s.term.grid();
    let mut wide = false;
    for col in 0..grid.columns() {
        let cell = &grid[Line(line)][Column(col)];
        if cell.c == '你' {
            wide = cell.flags.contains(Flags::WIDE_CHAR)
                && grid[Line(line)][Column(col + 1)]
                    .flags
                    .contains(Flags::WIDE_CHAR_SPACER);
        }
    }
    if !wide {
        return Err("你 cell lacks WIDE_CHAR + spacer".into());
    }
    s.send("echo 你好é\r".as_bytes())?;
    s.wait_row("你好é", 10)
        .map_err(|m| format!("typed unicode input not echoed back: {m}"))?;
    Ok("printed and typed unicode, wide cells flagged".into())
}

fn check_ctrl_c(c: &Candidate) -> Res<String> {
    let mut s = start_ok(c, None)?;
    s.line("sleep 30")?;
    s.wait_row("PROMPT> sleep 30", 10)?;
    s.pump(Duration::from_millis(800));
    let before = count_row(&s.term, PROMPT);
    let t0 = Instant::now();
    s.send(&[0x03])?;
    s.wait("prompt after Ctrl-C", Duration::from_secs(10), move |g| {
        count_row(g, PROMPT) > before
    })?;
    let took = t0.elapsed();
    s.line("echo after-int")?;
    s.wait_row("after-int", 10)?;
    Ok(format!("prompt back in {took:?}, next command ran"))
}

fn check_resize(c: &Candidate) -> Res<String> {
    let mut s = start_ok(c, None)?;
    s.master
        .resize(PtySize {
            rows: 30,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(e("pty resize"))?;
    s.term.resize(Size {
        cols: 100,
        rows: 30,
    });
    s.pump(Duration::from_millis(500));
    s.line("stty size; echo C=$COLUMNS L=$LINES")?;
    s.wait("C= row", Duration::from_secs(10), |g| {
        rows(g)
            .iter()
            .any(|(_, r)| r.starts_with("C=") && !r.contains('$'))
    })?;
    let cr = row_starting(&s.term, "C=").unwrap_or_default();
    let stty = has_row(&s.term, "30 100");
    let cols = cr == "C=100 L=30";
    let detail = format!(
        "stty size {}, $COLUMNS/$LINES {} (got {cr:?})",
        ok(stty),
        ok(cols)
    );
    if stty || cols {
        Ok(detail)
    } else {
        Err(format!("{detail}; {}", dump(&s.term)))
    }
}

fn ok(b: bool) -> &'static str {
    if b {
        "ok"
    } else {
        "no"
    }
}

fn check_history(c: &Candidate) -> Res<String> {
    let mut s = start_ok(c, None)?;
    s.line("echo hist-one")?;
    s.wait_row("hist-one", 10)?;
    s.send(b"\x1b[A")?;
    s.wait("recalled line", Duration::from_secs(10), |g| {
        count_row(g, "PROMPT> echo hist-one") >= 2
    })?;
    s.send(b"\r")?;
    s.wait("second output", Duration::from_secs(10), |g| {
        count_row(g, "hist-one") >= 2
    })?;
    Ok("Up recalled 'echo hist-one' and it ran again".into())
}

fn check_tab(c: &Candidate) -> Res<String> {
    let dir = std::env::temp_dir().join(format!("pty-spike-tab-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(e("mkdir"))?;
    std::fs::write(dir.join("tabcomplete_unique_file.txt"), "x").map_err(e("write file"))?;
    let result = (|| {
        let mut s = start_ok(c, Some(&dir))?;
        s.send(b"cat tabcomp\t")?;
        s.wait("completed file name", Duration::from_secs(10), |g| {
            rows(g)
                .iter()
                .any(|(_, r)| r.starts_with("PROMPT> cat tabcomplete_unique_file.txt"))
        })?;
        Ok("completed to tabcomplete_unique_file.txt".into())
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

fn check_alt_screen(c: &Candidate) -> Res<String> {
    let mut s = start_ok(c, None)?;
    s.line("echo main-marker")?;
    s.wait_row("main-marker", 10)?;
    s.line(r"printf '\033[?1049h\033[2J\033[H%sSCREEN\n' ALT; sleep 2; printf '\033[?1049l'")?;
    s.wait("alt screen shown", Duration::from_secs(10), |g| {
        g.mode().contains(TermMode::ALT_SCREEN)
            && has_row(g, "ALTSCREEN")
            && !has_row(g, "main-marker")
    })?;
    s.wait("main screen restored", Duration::from_secs(10), |g| {
        !g.mode().contains(TermMode::ALT_SCREEN)
            && has_row(g, "main-marker")
            && !has_row(g, "ALTSCREEN")
    })?;
    Ok("entered alt screen (content swapped), left it (main content back)".into())
}

fn check_exit(c: &Candidate) -> Res<String> {
    let mut s = start_ok(c, None)?;
    s.line("exit 3")?;
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        s.pump(Duration::from_millis(50));
        if let Some(st) = s.child.try_wait().map_err(e("try_wait"))? {
            return if st.exit_code() == 3 {
                Ok("exit code 3".into())
            } else {
                Err(format!("exit code {}, expected 3", st.exit_code()))
            };
        }
        if Instant::now() >= end {
            return Err(format!(
                "shell still running 10s after `exit 3`; {}",
                dump(&s.term)
            ));
        }
    }
}

pub type CheckFn = fn(&Candidate) -> Res<String>;

pub const CHECKS: &[(&str, CheckFn)] = &[
    ("prompt", check_prompt),
    ("echo", check_echo),
    ("colour", check_colour),
    ("unicode", check_unicode),
    ("ctrl-c", check_ctrl_c),
    ("resize", check_resize),
    ("history", check_history),
    ("tab", check_tab),
    ("alt-screen", check_alt_screen),
    ("exit-code", check_exit),
];
