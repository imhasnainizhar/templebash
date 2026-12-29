Rev: 2 | Updated: 2026-12-29

# Scope and quality (U-04, U-07, U-08)

In version 1: everything in these files, for Linux, Windows and macOS. Built in Rust. Open source under the repository's licence.
Not in version 1: AI features of its own, accounts, cloud sync, plugins for the terminal itself, SSH manager, signed installers.

- BR-scope-01 templebash itself never uses the network. Only programs the user starts do: the Claude installer, Claude Code, Codex, and commands typed in the shell.
- BR-scope-02 No usage data is collected.
- BH-scope-03 Installers are unsigned at first, so Windows and macOS show a warning; the install page explains it.
- NF-scope-04 First prompt within 1 s on Linux and macOS and 2 s on Windows, on the GitHub test machines, as the median of five starts. The first start after installing may take longer. ASSUMED 2026-12-29
- NF-scope-05 `cat` of a 100 MB text file never freezes the window: input is answered within 100 ms throughout. ASSUMED 2026-12-28
- NF-scope-06 Every Settings action can be done with the keyboard alone.
- BR-scope-07 Supported: Windows 10 22H2 and later, macOS 13 and later, Linux with X11 or Wayland. ASSUMED 2026-12-28
