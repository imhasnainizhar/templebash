Rev: 5 | Updated: 2026-12-29

# Interface contract

What each crate offers the others. The code holds the full signatures and docs; this file fixes
the decisions between crates. Changing a public signature needs the coordinator's approval.

## Versions

Rust 1.100.1 (`rust-toolchain.toml`), edition 2024, MSRV 1.95, `Cargo.lock` committed, `unsafe` forbidden.

| Crate | Version | Note |
|---|---|---|
| egui, egui-winit, egui-wgpu | 0.38.1 | decides wgpu and winit |
| wgpu | 30.0.2 | |
| winit | 0.30.13 | 0.31 is beta and egui does not use it |
| cosmic-text | 0.19.0 | |
| alacritty_terminal | 0.26.0 | |
| portable-pty | 0.9.0 | |

Shared versions are in `[workspace.dependencies]`; crates use `x.workspace = true`.
Stub crates start with `#![allow(unused_variables)]`; the slice that implements one removes it.

## Who owns which state

| State | Owner | Others get it as |
|---|---|---|
| Settings, undo history, settings file | `tb-store::Store` | `Arc<Settings>` snapshot |
| Built-in themes and templates | `tb-core::builtin` (constant, never stored) | `Settings::find_theme`, `find_template` |
| Shell process, screen, scrollback, selection, prompt marks, title, folder | `tb-term::View` | `GridSnapshot`, `ViewEvent` |
| Tabs, split tree, focus, divider sizes | `tb-panes::Workspace` | `PaneLayout` |
| GPU device, glyph cache, cursor animation | `tb-render::Renderer` | pixels |
| Open Settings section, unfinished input, open menu | `tb-settings` | `Request`, `Action` |
| `ViewId` numbers, `View`s by id, chrome grid (bars, borders), clipboard, windows, event loop | `tb-app` | |

Dependencies: every library depends on `tb-core` only (of ours). `tb-app` depends on all.

## tb-core

| Module | Types |
|---|---|
| `id` | `ThemeId`, `TemplateId`, `PieceId`, `ArtId` (text), `ViewId(u64)` |
| `geom` | `GridSize {cols, rows}`, `CellPos {col, row}`, `CellRect`, `PixelSize`, `CELL_ADVANCE` (width of a cell of the bundled font, in em) |
| `color` | `Rgb` (`#rrggbb`, `contrast_ratio`), `ColorRole`, `ParseColorError` |
| `grid` | `GridSnapshot`, `Cell`, `CellColor`, `Attrs`, `Underline`, `CellWidth`, `CursorState`, `Selection` |
| `clock` | `trait Clock { fn now(&self) -> Duration }`, `SystemClock`, `ManualClock::advance` |
| `input` | `Key`, `Modifiers`, `KeyEvent`, `MouseEvent`, `MouseKind`, `MouseButton`, `CellSide`, `COMMAND` (Cmd on macOS, else Ctrl) |
| `action` | `Action`, `Direction`, `KeyChord`, `Shortcut`, `default_shortcuts()` (Ctrl+Shift on Linux and Windows, Cmd on macOS; bash keeps its Alt keys, BR-term-16) |
| `theme` | `Theme`, `ThemeColors` (with `ansi: [Rgb; 16]`, `role()`), `CursorStyle`, `CursorShape` |
| `template` | `Template`, `Layout`, `LayoutMode`, `Piece`, `PieceKind`, `TextBox`, `BoxLine`, `Field`, `LineStyle`, `Fill`, limits (`MAX_PIECE_*`, `MIN_LAYOUT_WIDTH_PX`, `MAX_LAYOUT_WIDTH_PX`) |
| `art` | `TextArt`, the JSON of `docs/design-system/art`, unknown keys rejected; `library()` is the pieces built into the program; `MIN_PICTURE_WIDTH`, `MAX_PICTURE_WIDTH`, `MAX_PICTURE_NAME` |
| `settings` | `Settings` (serde, missing keys take defaults), `CursorSettings`, `WindowSettings`, `PaneStyle`, `ShellChoice`; limits `MIN_FONT_SIZE`, `MAX_FONT_SIZE`, `MIN_CURSOR_SPEED`, `MAX_CURSOR_SPEED`, `MAX_BLUR` |
| `change` | `Change`, `ThemeEdit`, `TemplateEdit`, `ColorSlot` |
| `builtin` | `themes()`, `templates()`; `DEFAULT_THEME`, `DEFAULT_TEMPLATE`, `default_theme()`, `default_template()` (new settings, and what stands in for one that is gone) |
| `layout` | `arrange(&Template, columns) -> Vec<Placed>`, `area(&Layout, columns, cell_width) -> Area`, `place(&Template, columns, cell_width, size) -> Vec<Placed>` |
| `start` | `compose(&Screen) -> Canvas`: the start screen as cells with colour roles |

### Grid snapshot

- `GridSnapshot::blank(size)`; cells row by row, `cell(pos)`, `cell_mut(pos)`, `cells()`, `size()`.
- Public fields: `cursor`, `selection`, `scroll_offset`, `history_len`, `alt_screen`.
- Colours stay unresolved: `Default`, `Indexed(0..=255)` (0 to 15 are `ThemeColors::ansi`), `Rgb`,
  `Role` (chrome only), `Surface`, `SurfaceHigh`. The renderer resolves them, so a theme change
  needs no new snapshot. `tb-term` turns colours a program redefined (OSC 4, 10, 11) into `Rgb`.
- The start screen's accent and faint are `Rgb`, the theme's own. A theme change before the first
  command draws it again (on Windows, where rows must not move, only recolours it); after a command
  what is drawn keeps those colours.
- `Attrs`: bold, dim, italic, strikeout, inverse, hidden. Underline is separate, with its own colour.
- A wide character is a `Wide` cell then a `Spacer` cell. Combining marks are in `combining`.
- Cursor: `pos`, `visible`, and `shape`/`blink` only when the program asked.
- Selection: viewport cells, inclusive, clipped to the screen, `block` for rectangles.

## tb-term (slice 2)

```rust
View::spawn(id: ViewId, ViewOptions { command: ShellCommand, size, scrollback_lines }, waker: Waker) -> Result<View, TermError>
view.poll_events() -> Vec<ViewEvent>            // never blocks
view.snapshot() -> GridSnapshot
view.send_key(&KeyEvent) -> Result<(), TermError>
view.send_mouse(&MouseEvent) -> Result<MouseOutcome, TermError>   // SentToProgram | Handled | Ignored
view.paste_needs_confirmation(&str) -> bool
view.paste(&str) -> Result<(), TermError>
view.open_with(compose), reopen_with(compose), has_opening()   // start screen, until a command runs
view.recolor_opening(&[(Rgb, Rgb)])              // its fixed colours, where it stands
view.feed_output(&[u8])                          // start screen; the shell does not see it
view.has_program_output()                        // the program has printed something to see
view.resize(GridSize), scroll(i32), scroll_to_bottom(), selection_text(), clear_selection()
view.at_empty_prompt(), is_busy(), title(), cwd(), exit_status(), id()
ShellCommand::system_default()                            // bundled bash, else the system's shell
ShellCommand::system_default_is_command_prompt() -> bool   // Windows with no bundle and no Git for Windows
installed_shells() -> Vec<InstalledShell { name, choice: ShellChoice }>   // Default first, WSL last
```

- `ViewEvent`: `OutputReady`, `Title(Option<String>)`, `Bell`, `Cwd(PathBuf)`, `CopyToClipboard(String)`, `Exit(ExitStatus { code: u32 })`.
- `Waker` is `Arc<dyn Fn() + Send + Sync>`, called from the view's threads; the app then polls.
- `TermError`: `Spawn { program, reason }`, `Pty`, `Io`, `Exited`.
- Inside the view: replies to the program (`PtyWrite`), bounded reader queue, exit by `try_wait`.
- Word and line selection come from `MouseEvent::clicks`; positions are relative to the view's grid.
- Bundle: `sh\` beside `templebash.exe`, `Contents/Resources/shell` in the macOS app, none on
  Linux. Its folders go first on `PATH` (`TB_PATH` repeats that after the login files).
- Output is not trusted. The folder of OSC 7 is kept only from an empty host, `localhost` or this
  machine's name, never one that begins with two slashes or backslashes, holds control characters
  or passes 1 KiB, and on Windows only with a drive letter. Titles are cut at 1 KiB, a cell keeps 16
  combining marks, and an OSC sequence is cut off at 4 MiB (title and link: 8 KiB).
- `paste_needs_confirmation` is also true when the program that turned bracketed paste on is no
  longer in front (Unix only); `paste` then sends no markers.
- On Windows `at_empty_prompt` and `is_busy` can list the processes (the shell's children count as
  running programs, WSL always does): call them when the user acts, not every frame. A look is
  reused for 200 ms unless input was sent.

## tb-render (slice 3)

```rust
Renderer::for_window(target: impl Into<wgpu::SurfaceTarget<'static>>, size: PixelSize, scale_factor: f64, style: RenderStyle, clock: Arc<dyn Clock>)
Renderer::offscreen(size, scale_factor, style, clock)        // both -> Result<Renderer, RenderError>
r.set_style(RenderStyle), resize(PixelSize, f64), cell_metrics(), grid_size()
r.render(&Frame, overlay: Option<&mut dyn FnMut(Overlay)>) -> Result<FrameStatus, RenderError>
                                             // FrameStatus { redraw_after, presented }
r.render_to_image(&Frame) -> Result<Image, RenderError>      // Image { size, rgba }
r.device_generation() -> u64                                 // goes up when a lost device is replaced
transparency_limit(&ThemeColors) -> u8   // most transparency, in percent, "keep text readable" allows
```

- `Frame { size: GridSize, layers: &[Layer] }`; `Layer { view: Option<ViewId>, origin: CellPos, grid: &GridSnapshot, focused }`.
  Layers draw in order. Bars, borders and the `/` menu are layers built by `tb-app`.
- `RenderStyle { theme: Theme, font_size, cursor: CursorSettings, window: WindowSettings, reduced_motion }`.
  Transparency and "keep text readable" are the renderer's; window blur is `tb-app`'s.
- All animation time comes from the `Clock`. `FrameStatus::redraw_after` schedules the next frame.
- A lost graphics device (driver update, GPU reset) is replaced by `render`, which then draws
  nothing and asks to be called again. When `device_generation` changes, `tb-app` drops what it
  made on the old device (the egui painters and contexts) before the next `render`.
- `Overlay { device, queue, encoder, target, format, size }` is where `tb-app` runs `egui-wgpu`.
- `tb_render::wgpu` re-exports wgpu. `RenderError`: `NoAdapter`, `Device`, `Surface`, `Font`.
- Box, block and braille characters are drawn by the renderer.
- Offscreen tests need a graphics adapter; the Linux CI runner may need a software Vulkan driver.

## tb-store (slice 6)

```rust
Store::open(path: PathBuf, clock: Arc<dyn Clock>) -> (Store, Option<LoadProblem>)
Store::unsaved(clock: Arc<dyn Clock>) -> Store     // no file: changes last as long as the store
store.snapshot() -> Arc<Settings>,  path()
store.apply(Change) -> Result<Applied { new_theme, new_template }, StoreError>
store.undo() / redo() -> Result<bool, StoreError>,  can_undo(), can_redo()
Change::AddPicture(Vec<TextArt>) | RemovePicture(ArtId) | RenamePicture(ArtId, String)
                                             // a picture with its smaller versions, one undo step
export_theme(&Theme) -> String
import_theme(&str) -> Result<Theme, ThemeFileError>          // then Change::AddTheme
```

- `apply` saves atomically before it returns. On `Err` nothing changed, except as below.
- Processes that share the file take turns with a lock (`<file>.lock`, removed after each save; a
  save waits at most 1 s for it). If another process wrote the file, `apply`, `undo` and `redo`
  read it first and make only their own change to it. A file that turned damaged or newer is not
  overwritten: the change is kept in memory and in the undo history, the call returns
  `StoreError::Write`, and it is saved with the next change once the file reads again. So after an
  `Err` the caller takes a new `snapshot`.
- Changes of one kind to one target within 800 ms are one undo step (as in the preview).
- Editing a built-in theme or template edits a copy, selects it, and reports its id (BR-set-05).
- `SelectTheme` also takes the theme's template and cursor style.
- Editing `Background`, `Text` or `Accent` recomputes the colours that depend on it, as `derive` in the preview does.
- What a newer version of the same settings version added is not damage: list entries (shortcuts,
  own themes, templates, art) and values (`theme`, `template`, cursor shape, pane line and colour,
  shell) with a name this version does not know are left out, show as their defaults, and are
  written back as they were. So is the template of an own theme that goes with a skipped template:
  the theme shows center-top and the file keeps the newer id. A new field on anything but art is still dropped on save, so it needs a new
  `SETTINGS_VERSION`.
- Piece `x`, `y`, `width` and `height` are limited to `template::MAX_PIECE_*`. A linked settings
  file is followed, also when its target is not there yet or is damaged.
- `LoadProblem`: `Damaged { kept_as, reason }`, `Newer { version: u32 }`, `Unreadable`. A missing
  file is not a problem. After `Newer` or `Unreadable` the file is left as it is and every change
  returns `StoreError::Write`.
- `StoreError`: `Write`, `UnknownTheme`, `UnknownTemplate`, `BuiltIn`, `Invalid`.
- `ThemeFileError`: `Json`, `NotATheme`, `TooLarge` (over 64 KiB), `Version` (a
  `"templebash-theme"` number other than 1), `Color`.
- Theme file, as the preview writes it: `{"templebash-theme": 1, "name", "template", "art",
  "cursor": {shape, blink, glide, trail}, "colors": {background, text, dim, accent, border, cursor,
  selection, ansi: [16]}}`. `border` is `faint`; colours not in the file come from `derive`.

When `TEMPLEBASH_READY_FILE` is set, `tb-app` creates that file, empty, after the first presented
frame that shows output from the shell (not the start screen). It never overwrites a file and says
nothing when it cannot create one. `packaging/speed.py` times the start with it.

Without a home folder `tb-app` has no settings file: it takes `Store::unsaved`, so it starts on the
defaults and changes last for the session, and it writes no log. `path()` of such a store is empty.

## tb-panes (slice 5; tabs in slice 4)

```rust
Workspace::new(first: ViewId, area: GridSize)
resize, new_tab(view) -> TabId, tabs, active_tab, select_tab, views(tab)
split(target, SplitDirection::{Right, Down}, new), close(view) -> Closed::{Focus, TabClosed, LastView}
focused, focused_in(tab), focus(view), focus_towards(Direction), swap_towards(Direction)
resize_focused(Direction, cells), drag_divider(DividerId, CellPos)
layout() -> PaneLayout { panes: [PaneRect { view, outer, inner }], dividers: [DividerRect { id, rect, split }] }
```

`MIN_VIEW` is 20 by 4. Errors: `PaneError::{UnknownView, UnknownTab, TooSmall}`. Cells are relative to `area`.

## tb-settings (slices 8 to 10)

```rust
SettingsUi::default(): open(Section), close(), is_open(), show(&mut egui::Ui, &Settings, History) -> Vec<Request>
  set_environment(Environment)                  // what the system and the program allow
  key(&KeyEvent, &Settings) -> Option<Vec<Request>>   // Esc, undo, redo, a new chord; None: forward to egui
  theme_path() -> &str                          // typed for import and export
  say(message, warning: bool)                   // one line at the bottom
Environment { file_picker, blur, reduced_motion, reserved: Vec<(KeyChord, &str)>,
              transparency_limit: Option<fn(&ThemeColors) -> u8> }   // tb-app passes the renderer's
ContextMenu::default(): open_at(egui::Pos2, has_selection), close(), is_open(), show(&mut egui::Ui) -> Option<Action>
  offer(Offer), key(&KeyEvent) -> Option<Action>, contains(egui::Pos2), take_theme() -> Option<ThemeId>
  set_own_themes(&[Theme])                  // listed under "Theme" after the built-in ones
  take_tab_choice() -> Option<TabChoice>    // Rename or Close
```

With `Offer::tab` the menu is a tab's: "Rename tab" and "Close tab" come first. A choice of one
returns some `Action` and leaves the `TabChoice`, so look for that first. The name is typed in the
top bar and `tb-app` keeps it for as long as the tab.

`Request`: `Apply(Change)`, `Undo`, `Redo`, `ImportTheme`, `ExportTheme(ThemeId)`, `ImportImage`,
`ChooseImages` (the system's file dialog; `tb-app` uses `rfd`, without GTK), `RunSetup`, `InstallClaude`, `OpenInstallPage`. `tb-app` carries them out. `tb_settings::egui` re-exports egui.

First-run setup is shown by the same `SettingsUi`: `open_setup(Found { claude, git })`, where
`claude` is `Claude::{Installed, Offer(command), Page(address)}`. While it is up `is_open` is true,
Esc closes it, and its choices leave as `Request::Apply`. `tb-app` shows it by itself only when there
is no settings file. `Offer` needs the `tb-app` build feature `claude-installer`, which release
builds refuse (BR-shell-09).

## tb-image (slice 9b)

```rust
convert(bytes, id, name, &Options) -> Result<Vec<TextArt>, ImageError>   // blocks; run off the UI thread
Options { width, style: Style::{Symbols, Blocks, Braille}, light_background, invert, contrast, threshold, paint: Paint::{Theme, Accent, Text} }
```

- The first piece has `options.width` cells (8 to 104), at most 40 rows. The others are its smaller
  versions at 72 and 34 cells, as `id.large` and `id.small`, linked by `fallback`.
- SVG, PNG, JPEG, WebP, GIF (first frame) and BMP, told apart by content. No file or address outside
  the bytes is read. SVG text, embedded pictures, filters, patterns and markers are not drawn or are
  refused; scripts are never run.
- An SVG is refused (`TooComplex`) for a `filter` other than `none` wherever it is written, a mask or
  clip path used inside a mask or clip path or inherited, a `use` that leads back to itself, a style
  sheet whose selectors use more than two combinators, `+`, attributes or `:first-child`, and text
  references, more than 256 children of a gradient, or over-long attributes and text.
- Limits: 16 MiB a file (SVG 2 MiB), 40 million pixels, and a bound on an SVG's elements, nesting,
  what `use`, clip paths and masks copy, style sheet work and drawing work.
- `ImageError`: `FileTooLarge`, `Unknown`, `PictureTooLarge`, `Damaged`, `Svg`, `Outside`,
  `TooComplex`, `Blank`.
- `tb-settings` does not depend on it. It hands `tb-app` the files and options to convert
  (`SettingsUi::art_job`), takes the pieces back (`images_converted`), and takes files from
  `add_images`. `art_path` is the typed file or folder that `Request::ImportImage` asks to read.

## tb-plugins (slice 11)

```rust
trait PluginAdapter: Send { fn tool(), fn canceller() -> Cancel, fn list() -> Result<Listing, PluginError>, fn run(&PluginAction) -> Result<(), PluginError> }
Claude { program, limits }, Codex { program, config, limits }, installed() -> Vec<Box<dyn PluginAdapter>>
installed_in(dirs, codex_config), search_dirs(), codex_config(), claude_program(), ACCOUNT_PLUGINS_URL
PluginAdapter also: fn available() -> Result<Catalog, PluginError>, fn marketplaces() -> Result<Marketplaces, PluginError>, fn run_marketplace(&MarketplaceAction) -> Result<(), PluginError>
```

`Listing`: `Plugins(Vec<Plugin>)` or `Unknown(raw)`. `PluginAction`: add, remove, enable, disable, update.
`PluginError`: `NotInstalled`, `Failed(tool's text)`, `Unsupported`, `TimedOut`, `Cancelled`, `Io`.
`Limits { timeout, cancel }`: 120 s for each command of the tool.

Calls block: run them off the event loop. `Cancel` stops an adapter for good; call `installed()`
again to go on. `run` returns `Ok` only when a new listing shows the change. `installed()` always
holds the Claude adapter, which lists as `NotInstalled` when Claude is missing.
`Unsupported`: account plugins (open `ACCOUNT_PLUGINS_URL`) and updating a Codex plugin.
A process that a tool leaves holding its output is stopped one second after the tool ends, and what
had arrived is read. `tb-app` stops a running job when its window goes, waiting one second at most.

`Catalog`: `Plugins(Vec<AvailablePlugin>)` or `Unknown(raw)`, holding what is not installed yet;
add one with `PluginAction::Add(id)`. `Marketplaces`: `Listed(Vec<Marketplace>)` or `Unknown(raw)`.
`tb-settings` does not depend on `tb-plugins`: its Plugins section takes `PluginUpdate`s and gives
`Request::Plugins(PluginRequest)`, and `tb-app` runs the tools on a thread. `claude_program()` is
for running `claude auth login` in a view (BR-plug-05).

`MarketplaceAction`: `Add(source)` or `Remove(name)`. A relative folder is read from the home
folder; a source holding quotes or shell signs such as `&` is refused. Removing a marketplace
takes its plugins off the list (Claude uninstalls them), so ask first. When a tool wants a
confirmation, `Failed` holds what it asks; nothing is ever confirmed for the user.

## Built-in choices

The preview names drawn shapes as theme art; the app uses the small library piece of each:
`daylight-sun`, `midnight-moon`, `organic-leaf`, `mars-planet`, `forest-pine`, and `temple-small`
for "Symbols and 3 boxes". Settings has no background image (U-21, BR-start-06).
