Rev: 9 | Updated: 2026-12-30

# Interface contract

What each crate offers the others. The code holds the full signatures and docs; this file fixes
the decisions between crates. Changing a public signature needs the coordinator's approval.
Parts marked (0.6.0) are new in that version.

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
| `template` | `Template`, `SizeClass`, `Arrangement`, `Arranged` (0.6.0, "Sizes" below), `Layout`, `Anchor` and `Crop` (0.7.0), `LayoutMode`, `Piece`, `PieceKind`, `TextBox`, `BoxLine`, `Field`, `LineStyle`, `Fill`, limits (`MAX_PIECE_*`, `MIN_LAYOUT_WIDTH_PX`, `MAX_LAYOUT_WIDTH_PX`) |
| `art` | `TextArt`, the JSON of `docs/design-system/art`, unknown keys rejected; `library()` is the pieces built into the program; `MIN_PICTURE_WIDTH`, `MAX_PICTURE_WIDTH`, `MAX_PICTURE_NAME` |
| `settings` | `Settings` (serde, missing keys take defaults), `CursorSettings`, `WindowSettings`, `PaneStyle`, `ShellChoice`; limits `MIN_FONT_SIZE`, `MAX_FONT_SIZE`, `MIN_CURSOR_SPEED`, `MAX_CURSOR_SPEED`, `MAX_BLUR` |
| `change` | `Change`, `ThemeEdit`, `TemplateEdit`, `SizeEdit` (0.6.0), `ColorSlot` |
| `builtin` | `themes()`, `templates()`; `DEFAULT_THEME`, `DEFAULT_TEMPLATE`, `default_theme()`, `default_template()` (new settings, and what stands in for one that is gone) |
| `layout` | `arrange(&Template, columns) -> Vec<Placed>`, `area(&Template, columns, cell_width) -> Area`, `place(&Template, columns, cell_width, size) -> Vec<Placed>`, `settled(&Template, SizeClass, narrowest, theme_art, own_art) -> Arrangement` (0.6.0; `Settings::settled` fills in the last three), `lower(&mut [Placed], most_rows, spare)`, `Template::drawn(columns) -> SizeClass` ("Sizes" below) |
| `start` | `compose(&Screen) -> Canvas`: the start screen as cells with colour roles, moving art at `Screen::time_ms`; `pace(&Template, theme_art, own_art) -> Option<u16>`: how long a frame shows, `None` when nothing moves |

### Grid snapshot

- `GridSnapshot::blank(size)`; cells row by row, `cell(pos)`, `cell_mut(pos)`, `cells()`, `size()`.
- Public fields: `cursor`, `selection`, `scroll_offset`, `history_len`, `alt_screen`.
- Colours stay unresolved: `Default`, `Indexed(0..=255)` (0 to 15 are `ThemeColors::ansi`), `Rgb`,
  `Role` (chrome only), `Surface`, `SurfaceHigh`. The renderer resolves them, so a theme change
  needs no new snapshot. `tb-term` turns colours a program redefined (OSC 4, 10, 11) into `Rgb`.
- The start screen's accent and faint are `Rgb`, the theme's own. A theme change before the first
  command draws it again (on Windows, where rows must not move, only recolours it); after a command
  what is drawn keeps those colours and that template, also when a new width rearranges it.
- `Attrs`: bold, dim, italic, strikeout, inverse, hidden. Underline is separate, with its own colour.
- A wide character is a `Wide` cell then a `Spacer` cell. Combining marks are in `combining`.
- Cursor: `pos`, `visible`, and `shape`/`blink` only when the program asked.
- Selection: viewport cells, inclusive, clipped to the screen, `block` for rectangles.

### Sizes (0.6.0, large 1.2.0; BH-start-05, BH-start-53, BH-start-55, BR-start-13 to 18)

```rust
enum SizeClass { Large, Wide, Medium, Small }
  SizeClass::of(columns: u16) -> SizeClass      // 160 or more, 100 to 159, 60 to 99, under 60: the view's own width
  design_columns(self) -> u16                   // 200, 112, 76, 44: what x and width of its pieces count in
struct Arrangement { layout: Layout, pieces: Vec<Piece> }
struct Template { id, name, layout, pieces,     // as before: the wide size
                  large: Option<Arrangement>,
                  medium: Option<Arrangement>, small: Option<Arrangement> }   // None: automatic
struct Arranged<'a> { layout: &'a Layout, pieces: &'a [Piece], design_columns: u16, automatic: bool }
  Template::new(id, name, layout, pieces) -> Template          // the other three automatic
  Template::at(&self, SizeClass) -> Arranged<'_>
  Template::drawn(&self, columns) -> SizeClass      // of(columns), but Wide for an automatic large size
  Template::own_sizes(&self) -> impl Iterator<Item = &Arrangement>
LayoutMode::{Responsive, MaxWidth, Stacked}     // Stacked: always one column
enum TemplateEdit { Name(String), At(SizeClass, SizeEdit), ResetSize(SizeClass) }
enum SizeEdit { Layout(..), AddPiece(..), UpdatePiece(..), RemovePiece(..), ReorderPiece(..) }   // as TemplateEdit had
```

- `arrange`, `place` and `start::compose` keep their signatures. They pick the size from `columns` through
  `at` and scale by its `design_columns`. Only drawing, editing and what goes over all sizes read the own
  sizes.
- An automatic size gives the wide pieces with 112 design columns, so it is drawn exactly as 0.5.0 draws
  that width. There is no second arranging rule.
- An automatic large size is the wide size in all but name: `Template::drawn` says `Wide`, so its pictures
  grow from 112 columns as they did before there was a large size. Why: existing templates must look the
  same on big windows after the update, and a second growth rule would drift from the first.
- An own large size is designed for 200 by 56 (`LARGE_COLUMNS`, `LARGE_ROWS`; it starts at `LARGE_FROM`).
  From 160 to 199 columns it shrinks as the other sizes do under their design width; above 200 its
  pictures grow. With too few rows `start::compose` places its pictures at full height and `layout::lower`
  takes out rows in which only pictures stand, so that they are cropped round their best point and what is
  under them moves up; only then does anything give way as in the other sizes. A user's crop is kept and
  cut further. The other sizes are not changed by this.
- `PerSize` values (suggestion lists) stay three, in the file too: the large size takes the wide one.
- Each own size holds full copies of its pieces, text and art too. A piece keeps its `PieceId` in every size,
  but a size may have pieces the others lack.
- The first edit of an automatic size makes it own: the store puts in `layout::settled`, today's placement at
  76 or 44 columns written as positions (`Stacked` when it was stacked; order, hidden pieces and height 0
  kept), and then makes the edit. The look at the design width does not jump.
- For the large size `settled` takes what is drawn at 200 by 56: positions, the height of each picture, the
  `size` and `crop` of pictures that grew, and the smaller version where one was used. That is why it needs
  the pictures (`theme_art`, `own_art`). It takes every reading as present, as it cannot know them.
  An `ArtSize` may therefore be larger than a piece, up to `MAX_WIDEST` each way.
- `stack_when_small` counts only for the wide size and what follows it. The store keeps it false in own
  large, medium and small sizes.
- `ResetSize(Large | Medium | Small)` makes the size automatic again; `ResetSize(Wide)` is `StoreError::Invalid`.
  Limits, repair and "remove this picture" go over all sizes. The 800 ms merge key holds the size, so edits
  of two sizes are two undo steps. Undo itself is unchanged: it restores whole settings.
- Editing any size of a built-in edits a copy, with the built-in's own sizes in it.

File form, by `#[serde(from, into)]` on a private file struct in `template.rs`:

- All sizes automatic: byte for byte the 0.5.0 form. Old files load unchanged as the wide size, and an older
  version reads the new file.
- Any own size: `layout.mode` is `"by_size"`, the real mode is beside it in `wide_mode`, and `medium` and
  `small` hold `{layout, pieces}`. 0.4.0 to 0.5.0 do not know that mode, so they skip only this template,
  show center-top for it and write it back untouched (`tb-store/src/newer.rs`,
  `tests/newer_template.rs`). `"stacked"` has the same effect. `SETTINGS_VERSION` stays.
- 0.7.0: with an `anchor` other than spread, or a `crop`, in any size, `layout.mode` is `"anchored"` in the
  same way, so 0.6.0 and older leave the template alone. A layout without `anchor` spreads out, as it always did.
- 1.2.0: with an own large size, `layout.mode` is `"large"` in the same way, before any other of these
  modes, and `large` holds `{layout, pieces}`. Why: 1.1.0 knows `framed`, `sized`, `anchored` and
  `by_size`, would read such a template without the `large` key and drop it on its next save. With a mode
  it does not know it leaves the whole template alone. Without a large size the file is as 1.1.0 writes it.
- Reading takes `large`, `medium` and `small` also without these modes; `"by_size"` without `wide_mode` is
  responsive.

Rejected: three whole templates per size under one id (three places for the name); only differences from the
wide size (an edit of wide would change the others, against BR-start-13); plain new fields (0.5.0 drops them
on save); a new `SETTINGS_VERSION` (0.5.0 would refuse the whole file).

## tb-term (slice 2)

```rust
View::spawn(id: ViewId, ViewOptions { command: ShellCommand, size, scrollback_lines }, waker: Waker) -> Result<View, TermError>
view.poll_events() -> Vec<ViewEvent>            // never blocks
view.snapshot() -> GridSnapshot
view.send_key(&KeyEvent) -> Result<(), TermError>
view.send_mouse(&MouseEvent) -> Result<MouseOutcome, TermError>   // SentToProgram | Handled | Ignored
view.paste_needs_confirmation(&str) -> bool
view.paste(&str) -> Result<(), TermError>
view.open_with(compose), reopen_with(compose), has_opening()   // start screen; has_opening: no command has run
compose: FnMut(Space) -> Vec<u8>;  Space { size: GridSize, rows: u16 }   // 0.6.0: rows is the most it may take
view.recolor_opening(&[(Rgb, Rgb)])              // its fixed colours, where it stands
view.play_opening() -> Option<bool>              // 0.7.0: the next frame, composed for the space it has and put
                                                 // where it stands; None: no whole block in sight
view.feed_output(&[u8])                          // start screen; the shell does not see it
view.has_program_output()                        // the program has printed something to see
view.resize(GridSize), scroll(i32), scroll_to_bottom(), selection_text(), clear_selection()
view.at_empty_prompt(), is_busy(), title(), cwd(), exit_status(), id()
ShellCommand::system_default()
ShellCommand::system_default_is_command_prompt() -> bool   // Windows without the bundle and without Git for Windows
```

- `ViewEvent`: `OutputReady`, `Title(Option<String>)`, `Bell`, `Cwd(PathBuf)`, `CopyToClipboard(String)`, `Exit(ExitStatus { code: u32 })`.
- `Waker` is `Arc<dyn Fn() + Send + Sync>`, called from the view's threads; the app then polls.
- `TermError`: `Spawn { program, reason }`, `Pty`, `Io`, `Exited`.
- Inside the view: replies to the program (`PtyWrite`), bounded reader queue, exit by `try_wait`.
- Word and line selection come from `MouseEvent::clicks`; positions are relative to the view's grid.
- Output is not trusted. The folder of OSC 7 is kept only from an empty host, `localhost` or this
  machine's name, never one that begins with two slashes or backslashes, holds control characters
  or passes 1 KiB, and on Windows only with a drive letter. Titles are cut at 1 KiB, a cell keeps 16
  combining marks, and an OSC sequence is cut off at 4 MiB (title and link: 8 KiB).
- `paste_needs_confirmation` is also true when the program that turned bracketed paste on is no
  longer in front (Unix only); `paste` then sends no markers.
- On Windows `at_empty_prompt` and `is_busy` can list the processes (the shell's children count as
  running programs, WSL always does): call them when the user acts, not every frame. A look is
  reused for 200 ms unless input was sent.
- Command Prompt and PowerShell mark their prompts only (OSC 133;A and B, around the user's own
  prompt), so Enter at a prompt stands for the start of a command and the next prompt for its end. A
  prompt replaced later in the session sends no marks: the view then counts as busy and asks.
- On Windows, and in these two shells anywhere, a new prompt mark turns bracketed paste off.

### The start screen in the grid (0.6.0; BH-start-15, BR-start-16)

Only the event-loop thread touches the grid; the reader thread only fills a queue. So nothing changes the grid
during a resize. What can be late is output the shell wrote for the old size, or before it saw a change.

`View::resize` does this in one call, for each new size, before the pty hears of it:

1. **Find.** The block is the run of rows from the very top of the scrollback whose first cell has the tag, with
   their wrapped rows. Its text, wraps joined and end spaces dropped, must equal what was last drawn.
2. **Lift.** Take those rows out, so that they are never reflowed. The cursor, `saved_cursor` and
   `prompt.start` go up by the same number of rows.
3. **Resize.** `Term::resize` reflows only what the shell and programs wrote, as in any terminal.
4. **Lay.** Put the block composed for the new width on top, and move the three back down by its rows. Rows that
   no longer fit go to the scrollback. The selection is dropped. Then `pty.resize`.

The rows below the block are moved as whole rows, never written again, so none is lost, repeated or reordered.
The block's last row must be on the screen, so at most one screen of rows is moved.

| How it is laid | When |
|---|---|
| **Free**: as many rows as it needs | no command has run (as 0.5.0); or on Unix, main screen, a marked prompt, the shell in front, and a shell that marks its commands |
| **Held**: as many rows as it had; composed for at most that many, blank rows fill up | a program is running; a shell without marks, or PowerShell, after a command; Windows |
| Not at all | the alternate screen is up: the main grid cannot be reached. The block reflows as text meanwhile |

- Held keeps every row below at its number. A Free lay follows at the next marked prompt, after the 200 ms
  settle time, when the last one was Held or skipped. Where Free is never allowed, Held is the end state, so
  the block never gets taller there and may leave out its lowest pieces.
- After the alternate screen the block may have been wrapped; step 1 joins the wraps, so it is still found.
- **Gives up for good** (the block is ordinary output from then on): the text differs, because a program wrote
  into it or erased it or the scrollback limit cut it, or no tag is left.
- **Leaves it for now**: its last row is above the screen (scrolled out, Ctrl+L), or the cursor is in it.
- `Mark::Running`, and Enter in shells without marks, set `opening.ran` instead of dropping the block.
  `has_opening`, `reopen_with` and `recolor_opening` still end there. `drop_stale` also runs only before that:
  after a command it could take real output for a stale copy.

**BR-start-16 cannot be promised with a free height at all times.** A program that places text by row number
(ConPTY always does, and full-screen programs that stay on the main screen) would write over other rows if the
block grew or shrank above it, and the terminal cannot tell such a program from others. Held is the nearest
safe behaviour. Copies of a wrapped prompt line that a shell leaves behind after a resize are the shell's own,
as in every terminal.

**Windows** must be proven on its CI runner first: ConPTY may draw its whole screen again after a resize, and it
does not know of the block. If it does, Windows keeps the 0.5.0 behaviour (reflow only) and the slice reports it.

Rejected: composing again after 200 ms of stillness (not live, and the block wraps meanwhile); drawing the block
as a layer outside the grid (it could not scroll away or be selected, BR-start-01); clearing and asking the
shell to draw again (loses output); waiting for the program to end (nothing moves during a long command).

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
  the theme shows center-top and the file keeps the newer id.
- A field this version does not know on `Settings`, `cursor`, `cursor.style`, `window`, `panes`,
  `suggestions` or `suggestions.list` is ignored and written back as it was, so a new field there
  needs no new `SETTINGS_VERSION`. 1.0.0 and older still drop it on save. The known names are those
  that `Settings::default()` writes: a field that is not always written, or an old name read through
  an alias, needs handling in `tb-store/src/newer.rs`, and a new struct needs its place in `STRUCTS`
  there. A new field inside a theme, template, piece or shortcut is still dropped on save, so it
  needs a new `SETTINGS_VERSION`, or a value beside it that old versions do not know ("Sizes" does
  that, also for the large size, which is a new field of a template).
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
              transparency_limit: Option<fn(&ThemeColors) -> u8>,   // tb-app passes the renderer's
              offer_wsl: bool, shells: Vec<ShellEntry { name, choice: ShellChoice }> }
  set_installs(Vec<InstallRow>)                 // how each install of setup goes
ContextMenu::default(): open_at(egui::Pos2, has_selection), close(), is_open(), show(&mut egui::Ui) -> Option<Action>
  offer(Offer), key(&KeyEvent) -> Option<Action>, contains(egui::Pos2), take_theme() -> Option<ThemeId>
  set_own_themes(&[Theme])                  // listed under "Theme" after the built-in ones
  take_tab_choice() -> Option<TabChoice>    // Rename or Close
```

With `Offer::tab` the menu is a tab's: "Rename tab" and "Close tab" come first. A choice of one
returns some `Action` and leaves the `TabChoice`, so look for that first. The name is typed in the
top bar and `tb-app` keeps it for as long as the tab.

Layout section (0.6.0, BH-set-04): the Wide, Medium and Small choice is the size being edited, not only a
preview. It is drawn at 112, 76 or 44 columns, says "Automatic" or "Edited" (`Arranged::automatic`), and shows
"Reset this size" for an edited medium or small. Every edit there leaves as `TemplateEdit::At` with that size.

`Request`: `Apply(Change)`, `Undo`, `Redo`, `ImportTheme`, `ExportTheme(ThemeId)`, `ImportImage`,
`ChooseImages` (the system's file dialog; `tb-app` uses `rfd`, without GTK), `RunSetup`, `Install(Install)`, `OpenInstallPage`, `OpenPolicies`. `tb-app` carries them out. `tb_settings::egui` re-exports egui.

First-run setup is shown by the same `SettingsUi`: `open_setup(Found { claude, git })`, where
`claude` is `Claude::{Installed, Offer(command), Page(address)}`. While it is up `is_open` is true,
Esc closes it, and its choices leave as `Request::Apply`. `tb-app` shows it by itself only when there
is no settings file. `Install` is `Git`, `Claude` or `Wsl`; `InstallState` is `Waiting`, `Running`, `Done`,
`Failed` or `RestartNeeded`. `tb-app` runs them one at a time, off the event loop, and says `Done` only
after it found the program. An install that runs is not stopped when templebash closes. Git on Windows
and Linux runs in a tab of its own instead: its row ends when the tab's program has ended, however it
ended (`Terminal::run_in_new_tab` returns what is gone then), and says `Done` when Git is there,
whatever the exit code. WSL that is there after an error is `Done` too.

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
path_for(program) -> Option<OsString>   // the PATH to start it with: search_dirs(), and its own folder for npm's `node`
learn_shell_path(chosen)                // asks the user's shell for its PATH once; blocks, 6 s at most; nothing on Windows.
                                        // tb-app opens no screen or setup until it has returned
shell_path(shell, variables, limit) -> Option<Vec<PathBuf>>   // one question, unix only
PluginAdapter also: fn available() -> Result<Catalog, PluginError>, fn marketplaces() -> Result<Marketplaces, PluginError>, fn run_marketplace(&MarketplaceAction) -> Result<(), PluginError>,
  fn add_from(&str) -> Result<(), PluginError>   // only after the user has seen the source and said yes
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
`tb-settings` does not depend on `tb-plugins`; the library screen of `tb-app` (below) runs the tools
off the event loop. `claude_program()` is for running `claude auth login` in a view (BR-plug-05).

`MarketplaceAction`: `Add(source)` or `Remove(name)`. A relative folder is read from the home
folder; a source holding quotes or shell signs such as `&` is refused. Removing a marketplace
takes its plugins off the list (Claude uninstalls them), so ask first. When a tool wants a
confirmation, `Failed` holds what it asks; nothing is ever confirmed for the user.

### MCP servers and marketplace updates (rules/mcp.md, BH-plug-14)

```rust
trait McpAdapter: Send { fn tool(), fn canceller() -> Cancel, fn servers() -> Result<McpListing, PluginError>, fn check() -> Result<McpChecks, PluginError>, fn run(&McpAction) -> Result<(), PluginError> }
installed_mcp(folder: Option<PathBuf>) -> Vec<Box<dyn McpAdapter>>   // folder of the view; Codex only when found
McpServer { name, scope: McpScope::{Local, User, Project}, target: McpTarget::{Command { program, argument_count }, Web { address }}, secret_names: Vec<String>, enabled: Option<bool> }
McpAction::{Add(NewMcpServer), Remove { name, scope }, Enable(name), Disable(name)}
McpListing::{Servers(Vec<McpServer>), Unknown}    McpChecks::{Results(Vec<McpCheck { name, state }>), Unknown}
McpState::{Connected, NeedsSignIn, Failed, Other}
mcp_login(tool, name) -> Option<(PathBuf, Vec<String>)>   // program and arguments to run in a view
NewMcpServer { name, scope, target: NewMcpTarget::{Command { program, args, env }, Web { address, headers }} }
MCP_REGISTRY_URL
MarketplaceAction::Update(name)
```

- `servers()` reads the tools' saved files and starts nothing: Claude `~/.claude.json` (user, and local under
  the folder) and `<folder>/.mcp.json`; Codex `config.toml` in its home and `<folder>/.codex/`. `check()` runs
  `claude mcp list`; for Codex `codex mcp list --json`.
- Secrets never leave the adapter: only names of variables and headers, the number of arguments, and web
  addresses as scheme and host, with `/…` for a path, because a path can hold a key too. `Unknown` holds no raw text, because it could hold a key.
  `Debug` of `NewMcpServer` hides values. Values are never passed as program arguments, where other programs could read them:
  Claude gets `claude mcp add-json <name> -` on standard input; Codex servers are written into `config.toml`
  with the rest of the file untouched.
- Claude has no command for on and off, so `Enable` and `Disable` are `Unsupported` there (BH-mcp-09).
- `run` returns `Ok` only when the saved files show the change.

### Agents (0.6.0; rules/agents.md)

`Tool` gets six more values: `Cursor`, `Grok`, `Gemini`, `Antigravity`, `Devin`, `Copilot`. What each can do is data
in `agent.rs`. Screens read the table and never match on `Tool`; only the constructors of adapters do.

```rust
agents() -> &'static [Agent],  agent(Tool) -> &'static Agent        // table order is screen order
installed_agents(dirs: &[PathBuf]) -> Vec<Tool>                     // Claude always; others when found
Agent { tool, name, word, programs: &[&str], missing: &str,         // word: what follows /mcp; missing: how to get it
        plugins: Support<PluginSupport>, mcp: Support<McpSupport>, skills: Support<SkillSupport> }
enum Support<T = ()> { Here(T), Elsewhere(&'static str) }           // where to do it instead (BR-agent-03)
PluginSupport { add, remove, update, on_off, marketplaces, address: Support, account: bool }
McpSupport { kinds: &[McpKind], headers: bool, scopes: &[McpScope], on_off, check, sign_in: Support }
enum McpKind { Command, Http, Sse }
SkillSupport { folder: Option<&str>, reads_shared: bool }           // folder under home
enum WebTransport { Http, Sse }                                     // NewMcpTarget::Web { transport, address, headers }
```

| Agent (word) | Program | MCP: file, how changed | Web address key | Plugins | Skills under home (`reads_shared`) |
|---|---|---|---|---|---|
| Claude Code (`claude`) | `claude` | `~/.claude.json`, `.mcp.json`; own command, values on stdin | as 0.5.0 | own command | `.claude/skills` (no) |
| Codex (`codex`) | `codex` | `~/.codex/config.toml`; file | `url` | own command; on and off by file | none: in Codex |
| Grok (`grok`) | `grok` | `~/.grok/config.toml`, `[mcp_servers.x]`; file | `url`, SSE with `type` `sse` | none: in Grok | `.grok/skills` (yes) |
| Gemini CLI (`gemini`) | `gemini` | `~/.gemini/settings.json`; file | `httpUrl`, SSE `url` | `gemini extensions` `list -o json`, `install <address or folder> --consent`, uninstall, enable, disable, update | `.gemini/skills` (yes) |
| Antigravity (`antigravity`) | `agy` | `~/.gemini/config/mcp_config.json`; file | `serverUrl` | `agy plugin` `list --json`, install (name@marketplace, GitHub address or folder), uninstall, enable, disable | `.gemini/config/skills` (yes) |
| Copilot CLI (`copilot`) | `copilot` | `~/.copilot/mcp-config.json`; file | `url` with `type` `http` or `sse`; a command is `local` | `copilot plugin` `list --json`, install (name@marketplace, git address or folder), uninstall, enable, disable, update | `.copilot/skills` (yes) |
| Devin (`devin`) | `devin` | `~/.config/devin/mcp_config.json`; file | none: commands only | none: in Devin (its list cannot be read) | `.config/devin/skills` (yes) |
| Cursor (`cursor`) | `cursor-agent` | `~/.cursor/mcp.json`; file | `url` (HTTP) | none: in Cursor | none: in Cursor |

JSON files have the root key `mcpServers`. CHECK is not known. Slice A8 checks it against the real program and
notes its version in the table's comment; until then it is `Elsewhere`, or the kind is left out of
`kinds`, and an agent whose program or file is not known is left out of the table. The same holds for names of
header keys (`headers: false` until known), project files, list formats, and each `reads_shared`.

- New agents have the scope `User` only, on and off and sign-in `Elsewhere("in <agent>")`. Check is `Here` when
  `<agent> mcp list` is known to connect; an answer in another format is `McpChecks::Unknown`.
- `mcp add` of the new agents is never run: it takes values as arguments, which other programs can read. Adding
  and removing edit the file instead.

One adapter serves each file format; the difference between agents is data:

```rust
// mcp_file.rs (JSON) and mcp_toml.rs (Codex and Grok; was mcp_codex.rs), both impl McpAdapter;
// each has: pub(crate) fn adapter(Tool, ..) -> Option<Box<dyn McpAdapter>>, which installed_mcp asks.
// plugin_cli.rs is the same for PluginAdapter and installed().
Shape { root: &str, command_type: Option<&str>, http: Option<WebKeys>, sse: Option<WebKeys> }
WebKeys { address: &str, kind: Option<&str>, headers: Option<&str> }     // kind: the value of "type"
// saved_file.rs: the only code that writes an agent's file
edit(path, FnMut(&str) -> Result<String, PluginError>) -> Result<(), PluginError>
// json_edit.rs: text in, text out
put(text, root, name, entry: &serde_json::Value) -> Result<String, JsonProblem>,  take(text, root, name)
```

- `edit` follows a link, reads, changes, reads again, and starts over once when another program wrote in between;
  then it renames a new file with the same permissions into place. A missing file counts as empty and is
  created for its owner only.
- `put` and `take` cut only the text of that one entry, so everything else stays byte for byte, order and
  spaces too (BR-mcp-16). Text that strict JSON refuses, comments too, is an error and the file stays.
- An entry of the same name is not overwritten: the add fails and says so.

Rejected: a new type beside `Tool` (every file changes for nothing); a trait per agent that screens call (eight
copies of one behaviour); an adapter file per agent; parse and print the whole JSON (changes the user's
spacing); a JSON-with-comments crate (new dependency for files we may leave alone).

### Pasted servers (0.6.0; BH-mcp-13, BR-mcp-14, 15)

```rust
// mcp_json.rs, pure
parse_servers(&str) -> Result<Vec<PastedServer>, JsonProblem>
PastedServer { name: Option<String>, target: NewMcpTarget, ignored: Vec<String> }   // Debug hides values
JsonProblem { line: usize, column: usize, why: &'static str }       // never holds text of the paste
holds(&Agent, &NewMcpTarget) -> Result<(), String>                  // in agent.rs: why this agent cannot hold it
```

- Forms: `{"mcpServers": {name: server}}`, `{"servers": {name: server}}`, or one `server` (it has `command`, `url`,
  `httpUrl` or `serverUrl`; the form then asks the name). At most 256 KiB and 50 servers.
- `command`, `args`, `env`; or an address with `headers`. `httpUrl`, `serverUrl` and a plain `url` are HTTP,
  `"type": "sse"` is SSE; the review can change it. Other keys are named in `ignored` and shown as left out.
- One server that is not valid refuses the whole paste. Names and addresses pass the checks of the form.

Rejected: parsing in `tb-app` (the forms belong with the formats of the agents); guessing at broken JSON.

### Skills (0.6.0; rules/skills.md)

```rust
// skills/mod.rs
list(places: &[SkillPlace]) -> Vec<Skill>                           // reads folders, runs nothing
SkillPlace { path: PathBuf, tools: Vec<Tool>, shared: bool }        // who is known to read it
skill_places(home: &Path, installed: &[Tool]) -> Vec<SkillPlace>
Skill { name, description, place: SkillPlace }
// skills/source.rs: folder;  skills/git.rs: git
stage_folder(&Path) -> Result<Staged, SkillError>,  stage_git(address: &str, &Limits) -> Result<Staged, SkillError>
Staged { source: String, skills: Vec<SkillPreview> }                // owns a temporary folder, gone on drop
SkillPreview { name, description, files: Vec<SkillFile { path, size, script: bool }> }
// skills/install.rs
install(&Staged, name: &str, to: &[SkillPlace], replace: bool) -> Vec<(SkillPlace, Result<(), SkillError>)>
remove(name: &str, from: &[SkillPlace]) -> Vec<(SkillPlace, Result<(), SkillError>)>
SkillError::{Exists, NotASkill, Refused(String), NoGit, Failed(String), Cancelled, Io}
```

- **Staging.** Both sources are copied to a temporary folder first; the preview and the install read only that
  copy, so what the user saw is what is installed. An address with several skills lists them; one is picked.
- **git** runs as a program without a shell: `clone --depth 1 --no-recurse-submodules --template= -- <address>`, hooks
  off, only the https and ssh protocols, `GIT_TERMINAL_PROMPT=0`, the usual time limit and Cancel. An address
  with a password in it is refused, because arguments can be read. `.git` is not part of the skill.
- **Checks**, while copying: a link that leads outside the skill's folder, or an absolute one, refuses the skill;
  other links are copied as links. Sockets, pipes and devices are refused. At most 1000 files, 50 MiB, 16
  levels. The name is the `name` of the front matter, letters, digits, `-` and `_` only, never a path.
- `name` and `description` are read by a small reader of the front matter (`key: value`, quotes, `>` and `|`). No YAML crate.
- **Install**: copy to a hidden folder beside the target, then rename it. `Exists` unless `replace`; then the old
  folder is renamed aside, put back when the second rename fails, and removed after. One failed place does not
  stop the others, and its hidden folder is removed.
- **Remove** takes one skill's folder in the places given. If that folder is a link, only the link goes.
- "All agents, also ones installed later" is the places `~/.agents/skills` and `~/.claude/skills`.

Rejected: linking every agent to one copy (Windows needs rights for links, and removing for one agent would break
the others); cloning straight into the target (a stopped download leaves half a skill); a git library.

## tb-app: the library screen (BH-plug-09 to BR-plug-20, rules/mcp.md, rules/skills.md)

`/plugins` and `/mcp` open a `Library` over one view. It is drawn as cells in that view's own pane; the
view's shell keeps running and polling below it, and closing the screen shows the shell's own grid again.
Nothing is written to the shell or its scrollback. Rejected: a program run in the shell (the shell is not
always at a prompt we may type into, and it would leave text behind); the start screen's path (it is
shell output and scrolls away); a layer over the whole window (other splits must stay usable).

```rust
// crates/tb-app/src/library/: no window, thread, process or egui in it; jobs.rs is the only exception
Library::new(page: Page, tools: Vec<Tool>) -> Library          // Page::{Plugins, Mcp}
library.key(&KeyEvent) -> Outcome, paste(&str), mouse(&MouseEvent) -> Outcome   // Outcome::{Stay, Close}
library.update(Update)                                         // results of jobs
library.take_jobs() -> Vec<Job>                                // what to run
library.draw(GridSize) -> GridSnapshot                         // colours are roles, so themes apply
```

- 0.6.0 changes the tabs and screens as below. MCP has Servers and Add. Tab and the arrow keys move,
  typing in Discover searches, Enter opens details or acts, Esc goes back one step and then closes. The keys
  that work are in the bottom border. Look: thin titled borders and dense aligned text (U-23).
- Works at the smallest view (20 by 4) without panic; long lists scroll and draw only the rows in sight.
- Text from tools is untrusted: control characters are dropped before drawing.
- `Terminal` keeps the libraries by `ViewId`. A focused view with a library gets its keys, paste and mouse;
  tab, split and window shortcuts still work. Jobs belong to the window, so the question on closing during a
  change stays (`Terminal::set_plugin_job`).
- Sign-in runs the tool's own command in a new tab, because it needs a real terminal.

### 0.6.0

```rust
Library::new(page: Page, start: Option<Tool>, agents: Vec<Tool>)    // Page::{Plugins, Mcp, Skills}
Tools { plugins, mcp, agents: Fn() -> Vec<Tool>, skills: Fn() -> Vec<SkillPlace> }     // each an Arc
Targets { rows: Vec<TargetRow { tool, ticked }> }                   // targets.rs
  Targets::picked(&self) -> Option<Vec<Tool>>                       // None while nothing is ticked
Job::Change { change: Change, tools: Vec<Tool> }                    // one job, one Permit
Change::{Plugin(PluginAction), PluginFrom(String), Marketplace(MarketplaceAction), Server(McpAction)}
Update::Done { change: ChangeName, results: Vec<(Tool, Result<(), String>)> }
Job::ListSkills,  Update::Skills(Vec<SkillPlace>, Vec<Skill>)
Job::Skill(SkillChange),  Update::SkillDone(Vec<(SkillPlace, Result<(), String>)>)     // one Permit
Job::Stage(String),  Update::Staged(Result<Staged, String>)     // a skill's preview; no Permit, nothing is changed yet
Command::{Plugins, Mcp, Skills}(Option<Tool>)
```

- **Plugins**: tabs Installed, Discover, Marketplaces, opened on Installed. Code names tabs by an enum, not by a
  number; search belongs to Discover.
- **`/mcp`** opens a list of the installed agents, each with its number of servers. Enter opens one agent's servers
  and actions; Esc goes back to the list. `/mcp <agent>` opens that agent, and Esc then closes. An agent
  without MCP says where to do it. One agent's servers are never in a list with another's.
- **Targets**: adding a plugin, server or skill first shows the pick list. Up and Down move, Space ticks, Enter goes
  on once one is ticked. An agent opened from its own screen starts ticked. For a plugin it lists the agents
  whose catalog offers the same `name@marketplace`. For a server the review names the ticked agents that
  cannot hold it (`holds`); those are not sent. An agent without the chosen scope gets the server for every
  folder. When some agents fail, the form stays and a second try goes only to those.
- **One change, several agents** (BR-plug-16, BR-plug-20): the runner takes one `Permit`, runs the agents in order, and
  gives it back after the last. An error does not stop the next agent. Cancel stops the running one and marks
  the rest "not started". The results screen has a line for each agent with its own error text, and lists
  are read again for every agent touched.
- **JSON step**: "Paste JSON" is a choice of the add form. In that step a paste is taken whole, its control
  characters but line ends turned into spaces, parsed at once and dropped. The screen shows only how many characters came
  and what was read, never the text; typed keys count but are not shown. It then fills the normal form, one
  server after the other ("1 of 3"), values as dots. A `JsonProblem` is shown in place and changes nothing.
  Values live in the form until it is saved or left, as for typed ones.
- **Plugin by address**: a row on Discover for each agent with `PluginSupport.address`. The address is shown without
  its user and password, and `PluginAdapter::add_from` runs only after a yes, because the agent may not ask itself.
- **`/skills`**: Installed (name, description, place, agents that read it) and Add. Add asks folder or address,
  shows the preview with every file and the warning about scripts, then the targets, then the results.
  "All agents, also ones installed later" is the first target and names the agents known to read the folder.
- The `/` menu lists `/plugins`, `/mcp` and `/skills`, and with an agent's word only the installed agents. A word typed
  for a missing agent opens the screen that says so, as for Codex in 0.5.0.
- New screens are files of their own in `library/` (`agents.rs`, `targets.rs`, `json_step.rs`, `skills.rs`), each with
  its state, keys and content; `state.rs` and `view.rs` only call them.

Rejected: one job for each agent (several permits, or a second change between two of them, against BR-plug-16);
agents side by side in parallel (some share files, and Cancel would be unclear); showing the pasted text with
masks (a value under an unknown key would show).

## Built-in choices

0.6.0 has 12 built-in templates: the six of 0.5.0 with the same ids and wide size, and six new ones, five of
them the new defaults of the five themes. Each has a medium and a small size made by hand. `DEFAULT_TEMPLATE` is the
new one of Midnight. A template the user has selected stays selected.
0.7.0 has 15: `big-temple`, `moon-valley` and `big-wordmark` are new, every one is anchored at the left,
and Forest starts with `side-left` (BR-start-19).
1.0 adds the themes Ocean, Dusk and Blossom after Forest (BH-start-11). They start with `columns` and `minimal-boat`,
`twin-cards` and `minimal-peaks`, and `card` and `minimal-cup`: neutral pieces, so the art theme filter has no entry for them.

The preview names drawn shapes as theme art; the app uses the small library piece of each:
`daylight-sun`, `midnight-moon`, `organic-leaf`, `mars-planet`, `forest-pine`, and `temple-small`
for "Symbols and 3 boxes". Settings has no background image (U-21, BR-start-06).

## Suggestions, clear and foreign banners (U-61 to U-63)

**tb-term**
- `View::typed_line(&self) -> Option<TypedLine>`; `TypedLine { text: String, cursor: usize /* byte offset */, cells_after: bool, start: CellPos }`. Read from the grid between the prompt's B mark and the cursor, joined over wrapped rows. `None` when: phase is not Input, full-screen, another foreground program, or the line has a second row that is not a wrap. `cells_after` = something other than blanks stands directly after the cursor on its row (a gap of 2 blanks ends the check, so a right prompt does not count).
- `View::shell_facts(&self) -> ShellFacts`; `ShellFacts { kind: ShellKind, history_file: Option<PathBuf>, aliases: Vec<(String, String)>, own_ghost: bool }`. bash, zsh and fish write these at their first prompt to a file in the integration's private temp folder. It does not travel as an escape sequence, because any output could forge that. `own_ghost` = fish with autosuggestions on.
- `View::set_clear_keeps_opening(bool)` (BH-term-16), `View::set_hide_startup_output(bool)` (BH-shell-16).
- `ViewEvent::StartupOutputHidden { rows: usize }`, `ViewEvent::StartupTakenOver { program: Option<String> }` (BR-shell-17). Each at most once per view.
- Ctrl+Backspace sends `ESC DEL` outside full-screen programs, which bash, zsh and fish all bind to "delete the previous word". Rejected: the kitty keyboard protocol. It needs release events, new encodings for every key, and alacritty_terminal 0.26 can panic in `push_keyboard_mode`; bash does not use it. cmd and PowerShell keep `0x08`, which ConPTY reads as Ctrl+Backspace.

**tb-suggest** (new; no egui, no tb-term, may use tb-core)
- `Engine::new(Sources) -> Engine`: owns one worker thread. `Sources { history_file: Option<PathBuf>, history_kind: HistoryKind /* Bash, Zsh, Fish, PowerShell, None */, path: Option<OsString>, aliases: Vec<(String, String)>, home: Option<PathBuf> }`.
- `Engine::ask(&self, Question { id: u64, line: String, cursor: usize, cwd: Option<PathBuf> })`, never blocks; a newer question replaces a waiting one. `Engine::poll(&self) -> Option<Answer>`. `Engine::ran(&self, line: &str, cwd: Option<&Path>)`. `Engine::new` takes a `wake: Box<dyn Fn() + Send>` called when an answer is ready.
- `Answer { id: u64, ghost: Option<String> /* only the rest after the line */, items: Vec<Item> /* at most 50, best first */ }`; `Item { label: String, replace: usize /* chars to delete before the cursor */, insert: String /* already quoted for the shell */, kind: ItemKind, detail: String }`; `ItemKind { History, Command, Alias, Subcommand, Option, Folder, File }`.
- The same id can be answered twice, first from what is cached and again when a slow read is done: the later answer wins. `Question.cursor` is a byte offset, `Item.replace` counts characters. The engine does not know `XDG_DATA_HOME` or `ZDOTDIR`: pass `history_file` from `shell_facts`.

**tb-core settings**: `Settings.suggestions: Suggestions { ghost: bool, list: PerSize<ListStyle> }`, `ListStyle { Popover, Strip, Off }`; `Settings.clear_keeps_start_screen: bool`, `Settings.hide_startup_output: bool`. All have serde defaults, so older files load.

**Cursor effects (U-65)**: `tb_core::settings::CursorSettings.effect: CursorEffect { None, Sweep, Fire, Ice, Forest }`, serde default `Sweep`. It is a setting of the user and not part of a theme's `CursorStyle`, so choosing a theme keeps it. `tb-render::effects` computes particles from the clock and a fixed seed, on the CPU, and hands them to the painter as quads; the number of live particles has a hard cap. Rejected: loading Ghostty shader files (GLSL from users, a full-screen pass for every frame, unclear licences). Our effects are our own code.

**Free size of pictures (U-66)**: `PieceKind::Art` gets `size: Option<ArtSize { columns: u16, rows: u16 }>`, serde default `None` = drawn as before, by the fallback chain. With `Some`, `start::compose` draws `tb_core::art::resized(&TextArt, ArtSize) -> TextArt` of the largest drawing of the same picture (its `master` when there is one), and `Crop` counts in cells of the drawing at that size, before cropping. `resized` is pure and deterministic, works on every frame, keeps the roles and the drawing's own kind of characters, and is fast enough for a drag (one frame of a 160x48 master in under 4 ms in release); callers cache by id and size. A size that does not fit the window shrinks in proportion instead of changing to another picture. Own pictures: `tb-store` keeps the source beside the settings; the settings window converts it again off the main thread, newest size first, and shows `resized` until the sharp one is there. Masters are pieces with the id suffix `-master`, hidden from the library list, found by `art::master_of(id)`.
