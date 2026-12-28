Rev: 3 | Updated: 2026-12-28

# Architecture

Serves `rules/`. Evidence: `spikes/pty/RESULTS.md`, `spikes/commands/RESULTS.md`, `spikes/bundle/` (still running).

## Shape

One native Rust program, one GPU surface per window. The terminal is drawn on a character grid by our own renderer; Settings and the right-click menu are drawn by egui on the same surface.

Rejected: a web view for Settings (a second runtime on each system, two sources of truth for themes); egui for everything (loses the terminal look, U-23); forking an existing terminal (its window, config and renderer would all need replacing).

| Crate | Owns | Knows nothing about |
|---|---|---|
| `tb-core` | settings, themes, templates, text art, layout maths; pure, no I/O | windows, shells |
| `tb-store` | the settings file: load, validate, save atomically, undo and redo | drawing |
| `tb-term` | one view: pty, screen grid, scrollback, selection, prompt marks | tabs, windows |
| `tb-panes` | window, tab and split tree, focus, divider sizes | shells, drawing |
| `tb-render` | glyphs, borders, cursor animation, transparency | input, settings file |
| `tb-settings` | the Settings window and the right-click menu (egui) | shells |
| `tb-plugins` | Claude and Codex adapters over their command line | drawing |
| `tb-app` | event loop, input routing, command menu, first-run setup; wires the rest | |

Every settings change goes through one call, `Store::apply(Change)`. The terminal and Settings both read the same snapshot, so there is no second copy to keep in step.

## Decisions

| Topic | Decision | Why |
|---|---|---|
| Pty and grid | `portable-pty` 0.9, `alacritty_terminal` 0.26 | passed 10 of 10 checks on all three systems, unpatched |
| Window and GPU | `winit`, `wgpu`, `cosmic-text`, `egui` | all on all three systems |
| Resize | set the pty size and rely on either `stty size` or `$COLUMNS` | Git for Windows bash updates only `$COLUMNS` |
| Terminal replies | write the grid's `PtyWrite` events back to the pty | programs ask for the cursor position |
| Exit | poll `try_wait`, never wait for end of output | Windows gives no end of output until the pty closes |
| Output flood | reader thread with a bounded queue; draw at most once per frame | NF-scope-05 |
| `/` menu | shell integration marks the prompt (OSC 133); menu only at an empty prompt, never on the alternate screen | BH-term-09, BR-term-10 |
| Box, block and braille characters | drawn by the renderer, not taken from a font | JetBrains Mono has no braille; joins stay seamless at any size |
| Text art | the JSON in `docs/design-system/art` is built into the program | one source for preview and app |
| Shell on Windows | trimmed Git for Windows | 104 of 110 command checks, against 77 for the Rust tools; includes Git |
| Shell on macOS | bash and GNU tools built from source, movable folder | 109 of 110 with the same tools from Homebrew |
| Claude plugins | `claude plugin … --json`; account plugins have scope `synced` and open in the browser | they cannot be changed from the command line |
| Codex plugins | `codex plugin …`; on and off through `~/.codex/config.toml`, edited without touching the rest | there is no command for on and off |
| Plugin output | an unknown format shows the tool's raw text and changes nothing | these command lines change often |

## Risks

| Risk | Plan |
|---|---|
| Blur and transparency differ per system | plain transparency everywhere, blur only where the system offers it |
| Real screens cannot be tested on GitHub machines | rendering is tested to an image; the user tries each build on a real computer |
| Old Windows 10 terminals, mouse and paste untested | covered in slice 2 |
| Bundle size and licences | bundle proof, then a legal check before release |

## Slices, one small pull request each

| # | Slice | Rules | Needs |
|---|---|---|---|
| 1 | Workspace, tests on three systems, `tb-core` types | | |
| 2 | One view: shell, grid, keys, mouse, paste, scrollback | shell-01, term-12 to 14, scope-05 | 1 |
| 3 | Renderer: text, colours, box and braille, cursor animation | term-01, 08 | 1 |
| 4 | Window, tabs, bars, input wiring: **first usable terminal** | term-02, 06, 07 | 2, 3 |
| 5 | Splits, dividers, border styles | term-03 to 05 | 4 |
| 6 | Settings file, undo, themes | set-05, 07 to 09, start-11, 12 | 1 |
| 7 | Start screen, templates, art library | start-01 to 10 | 4, 6 |
| 8 | Settings frame, Themes, Cursor, Window, Shortcuts | set-01, 02, 06, 10, term-15 | 4, 6 |
| 9 | Settings: Layout, Templates, Text art, image to text | set-03, 04, start-07 | 7, 8 |
| 10 | `/` command menu and right-click menu | term-09 to 11 | 4 |
| 11 | Claude and Codex plugins | plug-01 to 08 | 10 |
| 12 | Bundled shell on Windows and macOS, WSL profile | shell-02 to 07 | 4, bundle proof |
| 13 | First-run setup, Claude install | shell-08 to 10 | 8, 11 |
| 14 | Installers for three systems, licences, speed checks | shell-11, scope-03, 04 | all |

## Versions

All steps are built first; nothing is published before they are finished (U-38). Then versions are published once their checks pass on Linux, Windows and macOS (U-36, U-37).

| Version | Adds | Slices |
|---|---|---|
| 0.1.0 | window, tabs, splits, themes through the settings file | 1 to 6 |
| 0.2.0 | start screen, Settings screen, `/` menu and right-click menu | 7, 8, 10 |
| 0.3.0 | layout, template and text art editors, Claude and Codex plugins | 9, 11 |
| 0.4.0 | first-run setup, bundled shell, installers, full review and its fixes | 12, 13, 14 |
| 1.0.0 | only after the user approves the final result | |

The bundled shell and the Claude install checkbox stay out of a published version until their licence and terms questions are answered.
