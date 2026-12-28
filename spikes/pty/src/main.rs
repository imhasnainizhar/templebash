//! Throwaway proof: drive candidate shells in a PTY (portable-pty, ConPTY on
//! Windows) and judge them by the alacritty_terminal GRID, not raw bytes.
//!
//! Usage: pty-spike [--baseline NAME]... --cand "NAME|PROGRAM|ARG|ARG..."...
//! Exit code: 0 when the harness ran; 1 when a baseline candidate failed a
//! check; 2 when the harness itself broke (panic, no candidates).

mod checks;
mod session;

use std::io::Write;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use checks::{CheckFn, CHECKS};
use session::{Candidate, Res};

const HARD_LIMIT: Duration = Duration::from_secs(120);

// ------------------------------------------------------------------ main

struct Outcome {
    result: Res<String>,
    ms: u128,
}

enum Ran {
    Done(Outcome),
    HarnessBroke(String),
}

fn run_check(c: &Candidate, f: CheckFn) -> Ran {
    let (tx, rx) = mpsc::channel();
    let cand = Candidate {
        name: c.name.clone(),
        program: c.program.clone(),
        args: c.args.clone(),
    };
    let t0 = Instant::now();
    std::thread::spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&cand)));
        let _ = tx.send(r);
    });
    match rx.recv_timeout(HARD_LIMIT) {
        Ok(Ok(result)) => Ran::Done(Outcome {
            result,
            ms: t0.elapsed().as_millis(),
        }),
        Ok(Err(_)) => Ran::HarnessBroke("check panicked".into()),
        Err(_) => Ran::Done(Outcome {
            result: Err(format!(
                "HANG: no result within {HARD_LIMIT:?} (check or PTY teardown stuck)"
            )),
            ms: t0.elapsed().as_millis(),
        }),
    }
}

fn main() {
    let mut cands = Vec::new();
    let mut baselines = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--baseline" => baselines.push(args.next().unwrap_or_default()),
            "--cand" => {
                let spec = args.next().unwrap_or_default();
                let mut p = spec.split('|').map(str::to_string);
                if let (Some(name), Some(program)) = (p.next(), p.next()) {
                    cands.push(Candidate {
                        name,
                        program,
                        args: p.collect(),
                    });
                }
            }
            other => {
                eprintln!("unknown argument {other}");
                std::process::exit(2);
            }
        }
    }
    if cands.is_empty() {
        eprintln!("no --cand given");
        std::process::exit(2);
    }

    let mut results: Vec<(String, Vec<Outcome>)> = Vec::new();
    let mut broke = false;
    for c in &cands {
        let mut outs = Vec::new();
        for (id, f) in CHECKS {
            match run_check(c, *f) {
                Ran::Done(o) => {
                    println!(
                        "CHECK {} / {id}: {} ({} ms) {}",
                        c.name,
                        if o.result.is_ok() { "PASS" } else { "FAIL" },
                        o.ms,
                        match &o.result {
                            Ok(d) | Err(d) => d,
                        }
                    );
                    outs.push(o);
                }
                Ran::HarnessBroke(m) => {
                    println!("CHECK {} / {id}: HARNESS BROKE {m}", c.name);
                    broke = true;
                    outs.push(Outcome {
                        result: Err(format!("harness: {m}")),
                        ms: 0,
                    });
                }
            }
        }
        results.push((c.name.clone(), outs));
    }

    let mut table = String::from("| check |");
    let mut sep = String::from("|---|");
    for (n, _) in &results {
        table += &format!(" {n} |");
        sep += "---|";
    }
    table += &format!("\n{sep}\n");
    for (i, (id, _)) in CHECKS.iter().enumerate() {
        table += &format!("| {id} |");
        for (_, outs) in &results {
            table += if outs[i].result.is_ok() {
                " ok |"
            } else {
                " FAIL |"
            };
        }
        table += "\n";
    }
    table += "\nFailures:\n";
    for (n, outs) in &results {
        for (i, o) in outs.iter().enumerate() {
            if let Err(m) = &o.result {
                table += &format!("- {n} / {}: {m}\n", CHECKS[i].0);
            }
        }
    }
    println!("\n{table}");
    if let Ok(path) = std::env::var("GITHUB_STEP_SUMMARY") {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
        {
            let _ = writeln!(f, "### {}\n\n{table}", std::env::consts::OS);
        }
    }

    let baseline_failed = results
        .iter()
        .filter(|(n, _)| baselines.contains(n))
        .any(|(_, outs)| outs.iter().any(|o| o.result.is_err()));
    let code = if broke {
        2
    } else if baseline_failed {
        println!("baseline candidate failed a check");
        1
    } else {
        0
    };
    std::process::exit(code);
}
