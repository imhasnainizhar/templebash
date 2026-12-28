# Bundled shell and commands: which behaves most like Linux?

Throwaway proof (rules U-01 "exact like linux", U-04 Rust, U-08 offline). Nothing here is product code.

**Run:** https://github.com/imhasnainizhar/templebash/actions/runs/52264048679 (commit f67ef76, attempt 2).
Attempt 1 of that run produced the ubuntu and windows results; its two macOS jobs were cancelled by GitHub
("job not acquired ... macOS arm64 capacity"), and attempt 2 re-ran only those. An earlier run on the same corpus and harness
(https://github.com/imhasnainizhar/templebash/actions/runs/52261741993, commit 71d98e4) gave identical macOS and ubuntu
numbers; its Git-bash job failed on a workflow bug (MSYS rewrote an argument), fixed in f67ef76.

## Method

- 110 cases in `cases/*.sh` (a little over the 60-100 asked for). Each runs in a fresh empty directory with `HOME`,
  `LC_ALL=C.UTF-8`, `TZ=UTC` set the same for everybody.
- Expected stdout and exit code come from `harness.py gen` on the `ubuntu-24.04` runner: system `/bin/bash` (5.2.21) and Ubuntu's GNU tools,
  each case run twice (a case that differs between the two runs would fail the job). Logging shims record which external tools each case
  really used, so "missing" is measured, not declared by hand.
- Each candidate runs with a PATH made only of its own directories. Before any case runs, the candidate shell itself
  (`type -P`) resolves every tool; a tool resolving outside the candidate's directories fails the job. The resolved path of every tool is in each job log.
- Compared: stdout bytes and exit code. stderr is recorded, not compared (except where a case puts it on stdout with `2>&1`).
- **pass** = identical. **missing** = not identical and a tool the case needs is not in the candidate. **differ** = not identical, all tools present.
- Only CRLF to LF is normalised. Cases that passed only because of it: **0 for every candidate**.
- Failing cases do not fail the job; harness errors do (exit 2).

## Scores (110 cases)

| OS | Candidate | pass | differ | missing |
|---|---|---|---|---|
| Windows (windows-latest) | A: brush 0.5.0 + uutils bundle | 77 | 17 | 16 |
| Windows | **B: Git for Windows bash + its GNU tools** | **104** | 6 | 0 |
| macOS (macos-latest, arm64) | A: brush 0.5.0 + uutils bundle | 93 | 7 | 10 |
| macOS | **B: Homebrew bash + GNU tools** | **109** | 1 | 0 |
| Ubuntu (extra, baseline) | A: brush 0.5.0 + uutils bundle | 93 | 7 | 10 |

Versions (from the logs): brush 0.5.0; uutils coreutils 0.13.0, findutils 0.11.0, sed 0.3.0, uu_grep 0.2.0 (`grep 0.2.0`).
Git for Windows 2.56.1.windows.2: bash 5.3.20 (cygwin), coreutils 9.0, grep 3.12, sed 4.10, findutils 4.11.0, gawk 5.4.2, tar 1.35.
Homebrew: bash 5.3.20, coreutils 9.12, findutils 4.11.0, gnu-sed 4.10, grep 3.12, gawk 5.4.2, gnu-tar 1.35, diffutils 3.12, gzip 1.15.

### awk, tar and friends per candidate

| Tool | Rust bundle (all OS) | Git bash (Windows) | Homebrew (macOS) |
|---|---|---|---|
| awk | none (uutils has no awk) | GNU Awk 5.4.2 | gawk 5.4.2 |
| tar | none | GNU tar 1.35 | gnu-tar 1.35 |
| gzip, diff | none | yes | yes (gzip, diffutils) |
| bash, sh (for `#!/usr/bin/env bash`, `bash -c`) | none | bash | bash (no `sh`) |
| chmod, stat | **missing on Windows** (present on macOS and Linux) | yes | yes |

The OS has its own `tar` (bsdtar, Windows and macOS) and `awk` (macOS), but they are deliberately not on the candidate PATH, so they count as missing for the Rust bundle. Shipping them would be a decision for the product, not something this run measured.

## Notable failures, by name

**Rust bundle, same on Windows, macOS and Linux (7 differ)**

| Case | Expected | Actual | Likely owner |
|---|---|---|---|
| sed-gnu-extensions | `HELLO WORLD` | `Uhello world` (`\U` in a replacement not supported) | uutils sed |
| sh-background-wait | `rc=4` from `wait $!` of a failing subshell | `rc=0` | brush |
| sh-extglob-globstar | `a.c d/e/x.c` for `echo **/*.c` with `globstar` | `**/*.c` printed literally | brush |
| sh-trap-err | `err at line 3` (`$LINENO` in an ERR trap) | `err at line 2` | brush |
| sh-trap-signal | `got-usr1`, exit 0 for `trap ... USR1; kill -USR1 $$` | no output, shell killed by the signal (exit -10 / -30 / 138 by OS) | brush |
| text-unicode-roundtrip | `${#s}` = 19 characters | 32 (bytes) | brush |
| text-cut-chars | `cut -c1-5` of `héllo wörld` gives `héll` | `héllo` | the reference: Ubuntu coreutils 9.4 cuts bytes, newer GNU and uutils cut characters. Homebrew coreutils 9.12 fails this one case for the same reason, so it is a reference-version artefact, not a Rust defect |

**Rust bundle, missing (10 on macOS/Linux, 16 on Windows)**
awk-fields, awk-patterns-funcs, awk-printf-arrays, awk-sum-begin-end, sh-bigger-pipeline (awk); tar-create-list-extract, tar-gzip (tar, gzip);
text-diff, sh-process-subst (diff); sh-usr-bin-env-shebang (bash).
Windows adds six: fs-chmod-octal, fs-chmod-symbolic, fs-chmod-run-script (chmod), fs-touch-mtime, fs-cp-preserve-mtime, fs-hardlink (stat). The uutils `feat_os_windows` build has neither `chmod` nor `stat`.

**Rust bundle on Windows, extra differences (10 more than macOS)**
Nine are path separators: `find`, `ls -R`, and `grep -r` print `d\a.txt` where Linux prints `d/a.txt` (find-name, find-exec, find-type-depth, find-not-path-empty, find-print0-xargs, fs-ls-recursive, fs-mkdir-parents via `find`, fs-cp-recursive via `find`, grep-recursive). The tenth is text-error-messages: `cat.exe: nope: The system cannot find the f...` instead of `cat: nope: No such file or directory`.

**Git for Windows bash (6 differ, 0 missing)**

| Case | Expected | Actual |
|---|---|---|
| fs-chmod-octal | `640` | `644` (permissions are not kept on NTFS) |
| fs-chmod-symbolic | `740` | `644`, exit 1 |
| fs-symlink | `readlink` prints `t` | first line is the file content `target`, exit 1: `ln -s` did not make a real link (MSYS default, no `MSYS=winsymlinks` set) |
| sh-exit-126-127 | running a non-executable file gives 126 | the file was run (`hi`) |
| env-clean | `env -i A=1 B=2 printenv` prints `A=1`, `B=2` | prints nothing |
| text-unicode-roundtrip | `${#s}` = 19 | 20 (the emoji counts as 2) |

**Homebrew on macOS (1 differ):** text-cut-chars only, see above.

## Install size (apparent bytes, measured in the jobs; `sizes.txt` in each artifact)

| Candidate | Size | Notes |
|---|---|---|
| Rust bundle, Windows | 33.3 MiB (brush.exe 10.6, coreutils.exe 10.7, find 3.0, xargs 0.5, sed 2.3, grep 1.7, plus findutils extras) | the 107 applet names are links to `coreutils.exe`; I did not check that hard links (not copies) were made on the runner, which would be about 1.1 GiB if copied |
| Rust bundle, macOS arm64 | 35.2 MiB (brush 12.0, coreutils 10.3) | symlinks |
| Rust bundle, Linux x86_64 | 43.7 MiB | symlinks |
| Git for Windows | 437.9 MiB whole install, 188.9 MiB `usr/`, 94.6 MiB `usr/bin` | Git itself is installed on the runner; the minimal subset needed for bash + tools was not measured, so 94.6 MiB is an upper bound for the tools, not a trimmed bundle |
| Homebrew, macOS | 41.1 MiB for the nine formulae, 129.2 MiB with runtime dependency formulae (gettext 33.2, openssl@4 23.3, ncurses 9.7, pcre2 7.0, ...) | Cellar sizes; a redistributable build could link statically and avoid most of the dependency share. Not tried |

## Licences (from package metadata)

- Rust bundle: brush-shell, coreutils, findutils, sed, uu_grep are all **MIT** (crates.io metadata for the exact versions). The dependency graph resolved with `cargo metadata --filter-platform` has 488 (Linux), 483 (Windows) and 493 (macOS) crates, every `license` field is permissive: MIT, Apache-2.0, BSD-2/3, ISC, Zlib, Unicode-3.0, CC0, Unlicense, WTFPL (`terminfo`, Linux/macOS only), plus `self_cell` as `Apache-2.0 OR GPL-2.0-only` (choose Apache). That is metadata, not a read of each licence text.
- Homebrew formulae: all nine report **GPL-3.0-or-later** (`brew info --json=v2` in the job log).
- Git for Windows: Git itself is GPL-2.0 (the install's `LICENSE.txt`, "the only valid version of the GPL ... is v2"). The bundled bash, coreutils, etc. are the same GNU upstreams (GPL-3.0-or-later upstream), but I did not read a per-binary licence from the Git install, nor the licence of its Cygwin/MSYS runtime DLL. Not verified.
- The repository itself is MIT. Shipping GPL tools next to an MIT app is a separate-program question for the project to settle; this run says nothing legal.

## brush's `experimental-bundled-coreutils` feature (probe, not a candidate)

`cargo install brush-shell@0.5.0 --features experimental-bundled-coreutils` **builds on all three OS** (Linux, Windows, macOS arm64 in this run).
A smoke script run with PATH holding only the brush directory printed `ls is a shell builtin`, `ls (uutils coreutils) 0.12.0` and `HI` (from `tr`).
Size of the brush binary, default vs with the feature: Windows 10.6 to 22.2 MiB; macOS 12.0 to 24.0 MiB; Linux 14.5 to 29.7 MiB (about +11.6 to +15.2 MiB).
It bundles uutils 0.12.0, older than the 0.13.0 used above.
**Not verified:** the 110 cases were not run against it, so nothing is known about how many pass, whether `chmod`/`stat` exist there on Windows, or whether externals still win over the builtins.

## Recommendation

- **Windows: Git for Windows' bash and GNU tools (B).** 104 of 110 against 77, no missing tools (awk, tar, gzip, diff, bash included), and no path-separator or `.exe` error-message differences. Its remaining misses are Windows filesystem facts (chmod bits, symlinks) and one Cygwin character-count quirk. Cost: size (tools alone up to 94.6 MiB, trimmed subset unmeasured) and GPL licensing, against 33 MiB and MIT for A. A is not close to "exact like Linux" on Windows today: 16 missing, and `find`/`ls`/`grep -r` print backslashes.
- **macOS: GNU bash and tools (B), 109 of 110.** The Rust bundle gets 93 and lacks awk, tar, gzip, diff and bash. The Rust bundle is the lighter and MIT-licensed choice (35 MiB vs 41 MiB for the formulae alone, 129 MiB with dependencies), and its 7 differences are shell and sed behaviours that could be fixed upstream or avoided, so it is the fallback if GPL redistribution is not acceptable.
- **Across both:** a Rust-only stack misses exactly the same seven things on every OS (above), and has no awk or tar anywhere. If U-04 (Rust as main tech stack) means the product code, not the bundled shell, B on both OSes satisfies U-01 best. If the bundle must also be Rust and MIT, the work list is: awk, tar, gzip, diff, and `bash`/`sh` for shebangs; Windows `chmod`/`stat`, path separators and error messages; then brush's `wait` status, globstar, ERR trap line, signal traps and `${#s}`. That is a decision for the project owner; this run only measured.

## Not verified

- Interactive behaviour, prompt, completion, performance, and startup time; only non-interactive scripts were run.
- macOS on Intel, Windows without admin rights or with Developer Mode off, Windows Server versions other than the hosted `windows-latest`.
- `LC_ALL=C.UTF-8` on macOS and in MSYS: set for every candidate, but whether each platform honours it was not checked separately.
- The reference's own `awk` flavour on the Ubuntu runner (kept in the `expected` artifact `meta.json`, which I could not download; the artifact host is blocked from my sandbox). awk cases passed on both GNU Awk 5.4.2 candidates.
- Per-case detail beyond the first differing line for the Windows and macOS jobs: the logs carry the first differing line; the full `results.json` is in the run's `results-*` artifacts. The Rust-bundle differences on Linux were also reproduced locally with full stderr.
- Whether `tar`, `awk` on the OS would be acceptable fallbacks, and whether the hard-link shims on Windows were links or copies.
