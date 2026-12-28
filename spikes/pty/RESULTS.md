# PTY spike results

Question: do candidate shells work interactively inside a pseudo-terminal driven from Rust,
with the screen read from an `alacritty_terminal` grid, on Windows (ConPTY), macOS and Linux?

Run: https://github.com/imhasnainizhar/templebash/actions/runs/52260997925 (commit ee49d04, all three jobs green).
Runners: ubuntu-latest, windows-latest, macos-latest (Apple Silicon, aarch64). Crates: portable-pty 0.9.0, alacritty_terminal 0.26.0 (vte 0.15.0), brush-shell 0.5.0 built with `cargo install --locked`, Homebrew bash 5.3.20, Git for Windows 2.56.1 `bin\bash.exe`.

## Table (ok = passed; every cell below is ok)

| check | linux bash (baseline) | linux brush | mac Homebrew bash | mac brush | win Git bash | win brush |
|---|---|---|---|---|---|---|
| prompt appears | ok | ok | ok | ok | ok | ok |
| echo output | ok | ok | ok | ok | ok | ok |
| colour kept (SGR 31 -> fg Red) | ok | ok | ok | ok | ok | ok |
| unicode + wide chars | ok | ok | ok | ok | ok | ok |
| Ctrl-C stops `sleep 30`, prompt back | ok | ok | ok | ok | ok | ok |
| resize seen by shell | ok (stty, $COLUMNS) | ok (stty only) | ok (stty, $COLUMNS) | ok (stty only) | ok ($COLUMNS only) | ok (stty only) |
| Up-arrow recalls history | ok | ok | ok | ok | ok | ok |
| Tab completes file name | ok | ok | ok | ok | ok | ok |
| alt screen enter/leave restores content | ok | ok | ok | ok | ok | ok |
| `exit 3` -> exit code 3 | ok | ok | ok | ok | ok | ok |

## Failures

None. No candidate failed any check on any system, so there is no failure to describe.
Sanity check that the checks can fail: locally on Linux, `sh -i` (dash) failed `history` and
`tab` with the grid tail printed (`PROMPT> ^[[A`, `PROMPT> cat tabcomp`), and passed the rest.

## Differences worth knowing (passes, but not identical)

- brush 0.5.0 does not set `$COLUMNS` / `$LINES` (empty after resize on all three systems); `stty size` reports the new size. A terminal that relies on `$COLUMNS` in brush sessions would see nothing.
- Git for Windows bash: `stty size` did not report the new size under ConPTY; `$COLUMNS/$LINES` did. Which of the two works depends on the shell, so the check passes if either does.
- Git bash is slower to start (about 160 ms per check vs about 55 ms on Linux).

## Are portable-pty and alacritty_terminal usable as they are?

Yes, on all three systems, for this checklist, with no patches and no forks. Specifics:

- portable-pty 0.9: `openpty`, `spawn_command`, `try_clone_reader`, `take_writer`, `resize`, `try_wait` with `exit_code()` all worked on ConPTY, macOS and Linux. Child exit was detected with `try_wait` polling (reader EOF is not relied on, because ConPTY does not give EOF until the pseudo console closes).
- alacritty_terminal 0.26: `Term` plus `vte::ansi::Processor` fed with the PTY bytes gave a correct grid (colour, wide-char flags and spacers, alt-screen swap, scrollback). It compiled on all three systems with default features.
- The terminal's own replies must be written back to the PTY: the harness forwards `Event::PtyWrite` (cursor position answers) to the PTY writer. The harness always does this, so whether ConPTY or reedline needs it was not isolated.
- Needed harness care: a reader thread that always drains output, and a hard per-check limit so a stuck PTY teardown cannot hang the job.

## Not verified

- Whether answering `PtyWrite` is required: no run without it.
- macOS system `/bin/bash` 3.2, and Intel macOS (runner is aarch64).
- Windows: only the runner's ConPTY build; older Windows 10 ConPTY not tried. Git bash was run with `--norc --noprofile` (no login profile). PowerShell and cmd were out of scope.
- brush with `--input-backend` other than the default (reedline), brush with its experimental bundled coreutils, brush without `stty`/`sleep`/`cat` on PATH (the runners provide them; on Windows they came from Git for Windows).
- Not exercised: mouse, bracketed paste, long output throughput, multi-line prompts, resize while a full-screen program runs, scrollback after resize, locale other than UTF-8 (Linux `C.UTF-8`, macOS `en_US.UTF-8`; Windows set nothing).
- Timing is from shared runners and is not a benchmark.
- One run per system; no repeat to look for flakes. Checks use fixed waits (0.8 s before Ctrl-C, 0.5 s after resize) and 10 s deadlines.
