Rev: 2 | Updated: 2026-12-28

# Shell and commands (U-01, U-06, U-07, U-12, U-24)

- BR-shell-01 On Linux, a view runs the user's own installed shell and commands.
- BR-shell-02 On Windows and macOS, a view runs real bash and the GNU tools that come with templebash; nothing else has to be installed.
- BR-shell-03 The command test in `spikes/commands` gives the same output as Linux, except for the differences listed in "Known differences".
- BR-shell-04 The bundled tools never replace or change the system's own tools outside templebash.
- BR-shell-05 Git works on a fresh Windows install without a separate Git install. If the user already has their own Git for Windows, that Git and its saved sign-ins are used instead of the bundled one. On Linux and macOS the installed Git is used; if there is none, setup says how to get it. ASSUMED 2026-12-28
- BR-shell-06 On Windows, a WSL profile is offered only when WSL is installed. It is never the default unless the user picks it.
- BR-shell-07 The user can pick another installed shell as the default. ASSUMED 2026-12-28
- BH-shell-08 First-run setup asks for theme, start screen and "Install Claude Code" (a checkbox). Every step can be skipped, and setup can be run again.
- BR-shell-09 Claude Code is installed only when that box is ticked, with Anthropic's own unmodified installer. NEEDS-REVIEW (Anthropic's terms: ask Anthropic before release)
- BH-shell-10 If the Claude install fails, for example without internet, setup says so, finishes anyway, and offers it again later.
- BR-shell-11 Bundled GPL tools ship as separate programs with their licence texts and a way to get their source. NEEDS-REVIEW (legal check before release)

## Known differences
Windows: file permission bits, `ln -s` may copy instead of link, "not executable" exit code, `env -i` with some programs, width of some emoji.
