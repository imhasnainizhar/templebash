# Bundled bash + GNU tools as one self-contained folder (Windows and macOS)

Throwaway proof (rules U-01 exact like Linux, U-06 git with the terminal, U-08 offline, U-14 small commits, U-24 real bash and GNU tools). Nothing here is product code.

**Run:** https://github.com/imhasnainizhar/templebash/actions/runs/52330242845 (commit 158a414, attempt 4).
Attempts 1 to 3 were cancelled by GitHub for the macOS job only ("not acquired", about 15 minutes in the queue each); each re-ran only that job. The Windows job and the `expected` job of attempt 1 are part of the same run. The licence read of the source tarballs is a separate cheap run: https://github.com/imhasnainizhar/templebash/actions/runs/52367848034 (commit b841c19).
Earlier macOS attempts (run 52279210581, same scripts except `tar` linking, which failed on `_iconv`, fixed with `LIBS=-liconv`) built bash, coreutils, findutils, sed, grep, gawk; those were cached and reused in attempt 4, so their recorded seconds come from that earlier cold build. tar, gzip, diffutils and less were built in attempt 4.

## Method

- Corpus and harness: the 110 cases and `harness.py` of `spikes/commands`, not edited. Expected output from Ubuntu 24.04 bash 5.2.21 and its GNU tools.
- For each OS the finished folder is **moved** (`Move-Item` / `mv`) to a path with a space (`.../with space/Temple Bash/bundle`), the original and the whole build tree are removed and checked gone, then the corpus runs with only that folder's directories on PATH. The harness asks the bundle's own shell where each of the 48 tools lives and fails the job if one resolves outside the folder.
- No admin rights are used to run the corpus on macOS. On Windows the runner account is an administrator; the symlink probe below is the only part run as a standard user.
- Inputs: `pins.txt` (sha256 of every download, enforced by `fetch.py`, which deletes a file whose hash differs).

## Pinned inputs

| Input | Source | sha256 | Checked |
|---|---|---|---|
| PortableGit-2.56.1.2-64-bit.7z.exe (tag v2.56.1.windows.2) | github.com/git-for-windows/git/releases | 61c3b2828a05e801c8b0f70abfd6df3d8af8c25dfd117d96aadb28f6f326f391 | equals the digest GitHub reports for the asset |
| bash-5.3.tar.gz | ftp.gnu.org/gnu/bash | 0d5cd86965f869a26cf64f4b71be7b96f90a3ba8b3d74e27e8e9d9d5550f31ba | gpgv signature OK against gnu-keyring.gpg |
| coreutils-9.12.tar.xz | ftp.gnu.org/gnu/coreutils | a480198559733e9b3da999e90543ac6f888a2caa544d8d664c5a1f17e528e210 | signature OK |
| findutils-4.11.0.tar.xz | ftp.gnu.org/gnu/findutils | bfd19cb06cc71f3352d567e90284d8cdac02ac89774bbeadf0b533b0c11432fd | signature OK |
| sed-4.10.tar.xz | ftp.gnu.org/gnu/sed | b8e72182b2ec96a3574e2998c47b7aaa64cc20ce000d8e9ac313cc07cecf28c7 | signature OK |
| grep-3.12.tar.xz | ftp.gnu.org/gnu/grep | 2649b27c0e90e632eadcd757be06c6e9a4f48d941de51e7c0f83ff76408a07b9 | signature OK |
| gawk-5.4.2.tar.xz | ftp.gnu.org/gnu/gawk | b95e4909533b5f988c6b5e5539b3b3ddf76e7d7df02ca2e5b5b7d6f62db78e6a | signature OK |
| tar-1.35.tar.xz | ftp.gnu.org/gnu/tar | 4d62ff37342ec7aed748535323930c7cf94acf71c3591882b26a7ea50f3edc16 | signature OK |
| gzip-1.15.tar.xz | ftp.gnu.org/gnu/gzip | 9aa0cc780dec156b8282844833b342ab7cb08c25d2cd9a1869cdd0df31deff48 | signature OK |
| diffutils-3.12.tar.xz | ftp.gnu.org/gnu/diffutils | 7c8b7f9fc8609141fdea9cece85249d308624391ff61dedaf528fcb337727dfd | signature OK |
| less-710.tar.gz | greenwoodsoftware.com/less | d1008fb78dcae1323ddab664bcb352a61f022b1b131bd8018548e021d975ec7a | checksum only (no key for less was fetched) |

The pin runs (52276156496, 52277501656, 52277735055) recorded sha256 and the signature result on first download, so the hashes are trust-on-first-use plus the GNU signature, not a hash published by the authors in advance. bash is the 5.3 base tarball with none of the upstream patches applied (`bash --version` says 5.3.0; Homebrew's earlier 109/110 used 5.3.20).

## Windows: Git for Windows portable, trimmed

| Stage | Bytes | MiB | Files |
|---|---|---|---|
| Portable download (the `.7z.exe`) | 69,576,064 | 66.4 | 1 |
| Extracted, full | 440,907,838 | 420.5 | 9,540 |
| Trimmed, keeping Git Credential Manager | 279,400,570 | 266.5 | 3,112 |
| **Trimmed, final** (no Git Credential Manager) | **172,630,528** | **164.6** | 3,093 |
| Compressed, zip (deflate, level 9) | 68,554,653 | 65.4 | |
| Compressed, 7z (LZMA2, level 9) | 24,914,015 | 23.8 | |

Sizes are apparent bytes, every file counted (the release carries real duplicate copies of DLLs in `usr/bin`, `ucrt64/bin` and `ucrt64/libexec/git-core`, which a 7z archive stores once; zip does not).

What changed in this release: Git for Windows 2.56 is built for UCRT64, so the git tree is `ucrt64/`, not `mingw64/` (a 43 KB `mingw64/bin` stub remains). The 7z SFX stub's own `-o` switch extracted nothing on the runner, so the folder was extracted with `7z x` and `post-install.bat` was then run with `cmd /c` (five `.post` scripts were listed before it, none after; it took 1 to 2 s and exited with 1; what that exit code means was not examined).

Trimmed (`trim-windows.ps1`): git-bash.exe, git-cmd.exe, mintty, vim (41 MB) and xxd, all `share/doc`, man, info, locale, Tcl/Tk and git-gui/gitk, Perl (about 40 MB) and the git commands written in Perl (add--interactive, send-email, svn, cvs*, archimport, instaweb), gpg and its agents, git-lfs (13.7 MB), then Git Credential Manager with its UI libraries (31 MB + 24 MB), git-daemon, http-backend, http-push, imap-send, remote-ftp, scalar. `credential.helper` in the system gitconfig (`helper-selector`) was unset because its program is gone.

Largest remaining parts: `ucrt64/bin` 36.9 MB, `ucrt64/libexec/git-core` 46.7 MB (copies of the DLLs and of git.exe), `usr/bin` 64.4 MB, `usr/share` 13.4 MB (`magic.mgc` for `file` is 10.8 MB). More could go (the svn DLLs, pdftotext, antiword, docx2txt, tig, strace, the second `openssl.exe`) and the duplicates could become hard links; not tried.

### Corpus, moved folder, PATH = `usr\bin;ucrt64\bin` only

**104 of 110 pass, 6 differ, 0 missing.** Same score and same six cases as the untrimmed Git install measured in `spikes/commands`, so trimming and moving cost nothing on this corpus.

| Case | Expected | Actual |
|---|---|---|
| fs-chmod-octal | `640` | `644` (NTFS keeps no mode bits) |
| fs-chmod-symbolic | `740` | `644`, exit 1 |
| fs-symlink | `readlink` prints `t` | file content `target`, exit 1 (default MSYS makes a copy) |
| sh-exit-126-127 | 126 | the non-executable file ran |
| env-clean | `A=1`, `B=2` | nothing printed |
| text-unicode-roundtrip | 19 characters | 20 (emoji counts 2) |

With `MSYS=winsymlinks:nativestrict` set: **105 of 110**; `fs-symlink` passes, the other five stay (run as the runner administrator).

### Git from the moved folder

`git --version` 2.56.1.windows.2, exec path `D:/a/_temp/with space/Temple Bash/bundle/ucrt64/libexec/git-core` (found relative to the exe). init, add, commit, log, status, diff, local clone, stash: all worked. `git ls-remote https://github.com/...` exit 0, so the CA bundle is found from the moved folder (this one call needs network and was made at build time only). Git prints "LF will be replaced by CRLF" because the system config sets `core.autocrlf`. Removed on purpose, so not working: `git add -p` via Perl (not tested, the C version may remain), `git send-email`, `git svn`, signing with gpg, git-lfs, Git Credential Manager (pushes to GitHub need a token or another helper).

### Symlinks: does `MSYS=winsymlinks:nativestrict` fix it?

Probe run as a local standard user (`Start-Process -Credential`, no symlink privilege in its token), moved folder, Developer Mode set by registry value `AllowDevelopmentWithoutDevLicense`. The hosted runner has Developer Mode **on** by default (value 1); the probe set it to 0, probed, set it to 1, probed again.

| Account | Developer Mode | `MSYS=` | Result |
|---|---|---|---|
| standard user | off | default | `ln -s` succeeds but makes a **copy** (not a link) |
| standard user | off | `winsymlinks:nativestrict` | **fails**: `ln: failed to create symbolic link 'link': Operation not permitted`, exit 1 |
| standard user | off | `winsymlinks:native` | `ln` exit 0 and `readlink` works (a fallback link kind; whether it is a `.lnk` shortcut was not distinguished) |
| standard user | on | default | copy |
| standard user | on | `winsymlinks:nativestrict` | **real symlink**, `readlink` prints `target` |
| standard user | on | `winsymlinks:native` | link, `readlink` works |
| administrator (runner) | off | default | copy |
| administrator (runner) | off | `winsymlinks:nativestrict` | real symlink (the admin token holds `SeCreateSymbolicLinkPrivilege`, listed Disabled and enabled by the runtime) |

So nativestrict fixes the corpus case when the account may create symlinks: Developer Mode on, or an administrator token. For an ordinary user with Developer Mode off it makes `ln -s` fail instead of copying, which is the behaviour Linux scripts expect from an error but breaks scripts that ignore it. Whether to set the variable is a product decision; the other three misses (chmod, 126, env -i) are not touched by it. The full corpus was not run as the standard user.

## macOS: built from GNU source tarballs

Built with `build-macos.sh` on `macos-15` (arm64, Apple clang 17, deployment target 11.0), `--disable-nls`, no gmp, openssl, selinux, acl, xattr, readline, mpfr, pcre. Programs: bash, coreutils (not `stdbuf`), findutils, sed, grep, gawk, tar, gzip, diffutils, less. Bash links the system ncurses, tar the system libiconv.

| | arm64 | x86_64 (under Rosetta on the arm64 runner) |
|---|---|---|
| Built, apparent bytes (files) | 32,132,455 (30.6 MiB, 475) | 29,226,728 (27.9 MiB, 475) |
| Trimmed, stripped, re-signed ad hoc | **24,710,217 (23.6 MiB, 246 files, 135 names in `bin`)** | 22,040,431 (21.0 MiB, 246) |
| tar.gz | 7,442,254 (7.1 MiB) | 8,649,038 (8.2 MiB) |
| tar.xz | 2,400,176 (2.3 MiB) | 2,829,236 (2.7 MiB) |
| Build seconds, all ten packages | 503 | 5,309 (about 10 times slower under Rosetta) |
| Corpus, moved folder, only its `bin` on PATH | **108 / 110** | **108 / 110** |
| `lipo -archs` of bash, ls | arm64 | x86_64 |

Per package seconds, arm64: bash 43, coreutils 106, findutils 68, sed 43, grep 57, gawk 16, tar 67, gzip 27, diffutils 67, less 9. x86_64: bash 650, coreutils 1,271, findutils 811, sed 471, grep 480, gawk 179, tar 539, gzip 232, diffutils 565, less 111. The x86_64 build is a real x86_64 compile (clang `-arch x86_64`, configure run under `arch -x86_64`) but it was tested only on an arm64 machine through Rosetta, not on Intel hardware.

Trim removed man, info, doc, locale, include, pkg-config, static libraries, `bashbug`, gawk's extension and share directories.

**Failures (both architectures, same two):**

| Case | Expected | Actual |
|---|---|---|
| grep-perl | `42` | nothing, exit 2: `grep -P` is not available because PCRE was left out on purpose |
| text-cut-chars | `h\xe9ll` | `h\xe9llo`: the Ubuntu reference (coreutils 9.4) cuts bytes, coreutils 9.12 cuts characters; a reference-version artefact, as in the earlier Homebrew run |

Adding PCRE2 would fix `grep-perl` and add one library to ship; not tried. The earlier Homebrew run scored 109 with the same text-cut-chars miss.

**`otool -L` over every Mach-O in the bundle:** libraries loaded are `/usr/lib/libSystem.B.dylib` (160 loads), `/usr/lib/libncurses.5.4.dylib` (3) and `/usr/lib/libiconv.2.dylib` (2). Nothing under `/opt`, `/usr/local` or the build prefix. My check also printed 40 other names (basename, chmod, csv, dsv, kv, ...) as "non-system"; these match the names of bash's loadable builtins, which the install put in the bundle and which `otool -L` listed without a path. They are not dependencies; their exact files were not read (the artifact is not reachable from here). Do not ship them.

Relocation: 13 files contain the original build prefix as a string (names not captured in the log). The corpus still passes after the move, so none of those mattered to the 110 cases; likely candidates are the gzip and grep helper scripts and bash's compiled-in default PATH, not confirmed.

## Licences

Read from the shipped files. "Windows" = this PortableGit folder, "macOS" = the pinned tarballs (their `COPYING` copied into `share/licenses/<pkg>/` of the bundle; the tarball text was re-read in run 52367848034).

| Program | Windows: printed by the program itself (`--version`) | macOS: file in the pinned tarball |
|---|---|---|
| bash 5.3 | "License GPLv3+" | COPYING GPL Version 3; sources say "either version 3 of the License, or" |
| coreutils (9.0 on Windows, 9.12 macOS) | "License GPLv3+" | COPYING GPL 3; "License GPLv3+" in source |
| findutils 4.11.0 | "License GPLv3+" | COPYING GPL 3 |
| sed 4.10 | "License GPLv3+" | COPYING GPL 3 |
| grep 3.12 | "License GPLv3+" | COPYING GPL 3 |
| gawk 5.4.2 | "either version 3 of the License, or" | COPYING GPL 3 |
| tar 1.35 | "License GPLv3+" | COPYING GPL 3 |
| gzip | prints the GNU General Public License URL, no version on that line | COPYING GPL 3; source headers "either version 2 ... or version 3" |
| diffutils | "License GPLv3+" | COPYING GPL 3 |
| less | prints only "Copyright (C) 1984-2026 Mark Nudelman" | COPYING GPL 3 **and** LICENSE titled "Less License" (a second, separate file) |
| git | prints no licence; root `LICENSE.txt` is the GPL v2 text with Linus Torvalds' note that only version 2 is valid for the project | not shipped on macOS |
| ssh, curl | print no licence line | not shipped on macOS |

**MSYS/Cygwin runtime DLL (`usr/bin/msys-2.0.dll`, Windows):** its own version resource reads "Cygwin POSIX Emulation DLL", company "Red Hat", "Copyright (c) Cygwin Authors 1996-2026", ProductName MSYS2, version 3.6.12. **The portable folder contains no licence text for it, and none for bash, coreutils, findutils, sed, grep, gawk, tar, gzip, diffutils or less**: `usr/share/doc` does not exist and `usr/share/licenses` holds only library packages. The only licence documents in the release are the root `LICENSE.txt` (git, GPL v2) and the library directories below. What licence the DLL is under is therefore not stated by anything in the folder; I did not read it from MSYS2's package files, so this table makes no claim about it.

Library licence directories the Windows folder ships (`usr/share/licenses`, `ucrt64/share/licenses`), first lines as read: brotli, bzip2, c-ares (MIT), curl ("COPYRIGHT AND PERMISSION NOTICE"), dos2unix ("FreeBSD style"), expat, file, gcc-libs/libgcc/libstdc++ (LGPL 2.1, GPL 3 and "GCC RUNTIME LIBRARY EXCEPTION Version 3.1"), gettext-runtime ("partially under the LGPL"), libassuan (GPL 3), libedit, libffi, libiconv (GPL and LGPL files), libksba ("mixed GPL and LGPL"), libnghttp2/nghttp2 (MIT), libopenssl/openssl (Apache 2.0), libpsl, libsasl (CMU), libsqlite (public-domain dedication), libssh2, libtasn1 (GPL and LGPL files), libunistring (GPL and LGPL files), libwinpthread, libzip, ncurses, openssh ("LICENCE"), p11-kit, pcre2, tzdata, wineditline, xz (several files incl. GPLv2/GPLv3/LGPL/0BSD), zlib, zstd, docx2txt-rs (GPL 3 text). The directories for mintty, vim and perl-* are still present although those programs were trimmed away.

**What source has to accompany a release (facts only):** GPL version 3 section 6, as shipped in the libassuan `COPYING` and printed by the job, lists the ways to convey object code: (a) with the Corresponding Source on a durable physical medium, (b) with a written offer valid for at least three years and for as long as spare parts or support are offered, (c) one-off copies with the offer you received, (d) offering access to the Corresponding Source from a designated place at no further charge, with directions next to the object code, and keeping it available as long as needed, (e) peer-to-peer with notice. For the macOS bundle the corresponding source is the ten pinned tarballs above plus `build-macos.sh` (configure flags); bash 5.3 had no patches applied. For the Windows bundle the programs are Git for Windows' builds and this run did not read where their source is published or whether any of them is patched. Git itself is GPL v2 per `LICENSE.txt`. LGPL, Apache 2.0 and the other library licences above carry their own notice requirements; this run did not read them in full.

## Recommended layout

**Windows** (one folder, any path, no install, no registry):
```
<app>\sh\                  (the trimmed PortableGit tree, unchanged inside)
  usr\bin\                 bash.exe, sh.exe, GNU tools, msys-2.0.dll  <- on PATH
  ucrt64\bin\              git.exe and its DLLs                        <- on PATH
  ucrt64\libexec\git-core\ git helpers (found relative to git.exe)
  etc\ usr\ucrt64 share ... gitconfig, profile, CA bundle
  LICENSE.txt + added licences\   (bash, coreutils, ... texts and the MSYS runtime notice must be added; the release has none)
```
Start `usr\bin\bash.exe` directly with PATH = those two directories and a `HOME` of the app's choosing. Decide on `MSYS=winsymlinks:nativestrict` and Developer Mode separately; decide on an editor (vim removed, `nano.exe` still in `usr/bin`). Ship the 7z form (23.8 MiB) or an installer around it.

**macOS** (per architecture, or `lipo` the binaries into one universal tree):
```
<app>/shell/
  bin/        bash, sh -> bash, coreutils, find, xargs, sed, grep, awk -> gawk, tar, gzip, diff, less
  libexec/    findutils helper (frcode)
  share/licenses/<pkg>/COPYING   (already produced by the build)
  share/licenses/<pkg>/SOURCE    (tarball name)
```
PATH = `<app>/shell/bin` only; no `lib/bash` loadables. Binaries are ad-hoc signed after strip; a signed and notarized app is a separate step. About 7 MiB downloaded.

## Not verified

- Real Intel hardware (x86_64 was built and run under Rosetta on arm64), macOS older than 15 (deployment target 11.0 is set, not run), Windows on arm64 or Server editions.
- Gatekeeper and quarantine behaviour of the unsigned or ad-hoc-signed macOS binaries; code signing on Windows.
- The full corpus as a standard Windows user, and with Developer Mode off (only the `ln -s` probe was); whether the SFX-run post-install and the `7z` plus `post-install.bat` path give identical folders.
- "No network at run time" was not enforced by isolation; the corpus and tools simply make no network calls (only the one git `ls-remote` check at build time does).
- Interactive use, startup time, prompt, completion, locale other than `C.UTF-8`.
- Which 13 macOS files hold the build prefix, and whether bash's compiled-in default PATH or the gzip helper scripts break after the move; the macOS `licences.txt` artifact (not reachable from the sandbox; the source-tarball read stands in for it); the Windows licence of `msys-2.0.dll`.
- `git add -p`, `git rebase -i`, hooks and other git paths after the Perl and gpg trim; git credential helper replacement.
- Later releases: the pins are for one date (2026-12-28).
