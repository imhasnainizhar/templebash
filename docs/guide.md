# Guide

## First steps

1. **Open templebash.** A short setup asks for a theme and a start screen. It then offers an **Install Claude Code** box, unticked, with a link to Anthropic's policies, and on Windows without WSL an **Install WSL** box. If Git is missing, setup says so and starts the system's own way of installing it when you go on. On Windows and Linux that install runs in a new tab, where you answer what it asks, such as winget's terms or your password. You can skip any step, or leave setup with Esc.
2. **Type a command.** The start screen scrolls away like other output.
3. **Type `/` on an empty prompt.** The command menu opens. Type to filter it, press Enter to run a command, or press Esc to close it.
4. **Right-click.** The menu has copy, paste, new tab, splits, theme, plugins and Settings.

Run `/setup` to see the setup again.

### Where the commands come from

templebash does not ship a shell or Linux commands. A built-in Bash is not in this version.

| System | Shell | What that means |
|---|---|---|
| Linux | The one in `$SHELL` | Your own commands and config files. |
| macOS | The one in `$SHELL`, as a login shell | The Mac's own tools, so some commands differ from Linux. |
| Windows | bash from Git for Windows, if it is installed | Linux commands work. |
| Windows without Git | Command Prompt (`cmd.exe`) | Linux commands are missing, and templebash says so. |

On Windows with WSL, you can run a WSL distribution instead. Pick it in [**Settings**, **Window**](#settings-and-log).

## Start screen and text art

The start screen shows in the first view of a new window. 28 templates come built in, and the **Layout** editor in Settings lets you drag, resize, add and remove its pieces.

These thirteen fill a wide window with large art and text:

| Template | What it shows |
|---|---|
| New Year | Drones write 2027 over homes and a park, under MAKE. BREAK. SHIP., with boxes about this computer and the day below. |
| Departures | A flip board with the readings set out like a timetable. |
| Launch pad | A pre-flight checklist beside a rocket about to leave. |
| Neon street | A neon sign and a rainy street over one strip of facts. |
| Waterfall | Falling water in the middle, readings on both banks. |
| Lighthouse watch | A turning light over a sea as wide as the window, with the readings under it. |
| Panorama | A cabin at night across the window, over boxes and a strip with the day. Smoke, light, stars and trees move. |
| Control room | The Mars base over three boxes, and readings at its side. In wide and medium windows, a pickup truck drives past the base. |
| Gallery filmstrip | A temple by a lake at night over three small framed pictures. |
| Gallery launch night | A rocket lifting off and a temple by a lake, in two equal frames beside a column of text. |
| Gallery triptych | Three tall pictures side by side, with a short caption under each. |
| Gallery night shift | Large lettering and a text column beside four equal frames: a cabin, a rocket, a lighthouse and a rainy town. |
| Magazine | Four pictures in a grid beside a column of boxes. |

A start screen has a large, a wide, a medium and a small size, for windows and splits of different widths. The large size is for windows of 160 columns and more, and is designed for 200 columns by 56 rows. Pick the size in **Layout** and edit it by itself. A size you have not edited follows the wide one; the large one then shows it with larger pictures. On Linux and macOS the start screen rearranges while you resize.

The canvas of the large size shows the whole of 200 columns by 56 rows, with a mark where the prompt starts. **As in this window**, beside the sizes, shows the template at the columns and rows of your window; you cannot edit there.

In a narrow window, a text box that would be squeezed moves to a new row, and goes back when there is room again. **Narrowest text box**, under **Narrow windows** in **Layout**, sets the width at which it moves: 24 columns unless you change it.

A picture too wide for the window gets smaller first, and is then cropped around its best point. A picture that you cropped yourself stays as you cropped it. For a picture of your own, **Keep in view** on the **Text art** page chooses the part to keep, such as the middle or a corner.

The built-in templates stand at the left edge of the window. In **Layout**, **In a wide window** puts a start screen at the left, in the middle, or spreads it out.

With **Fill the window**, pictures grow in a wide window until they reach its edge or the next piece. Text boxes stay where you put them. **Pictures too tall** decides, for each size, what happens when a picture would get too tall: **Crop to fill** cuts it and still reaches the edge, **Never crop** stops it there.

To set how far one picture grows, select it and pick **Up to a width** under **In a wide window**, then set **Widest**. Its own width keeps it at that size. With **Automatic**, detailed pictures grow and simple ones, such as the planet, keep their size.

To crop a picture, select it in **Layout** and turn on **Crop the picture**. Drag an edge or corner to cut it, or drag the picture to choose the part that shows. **Show the whole picture** brings it all back.

To resize a picture, select it and drag an edge or corner; a corner keeps the proportions unless Shift is held. **Width** and **Height** do the same, and **Original size** goes back.

To frame a picture, select it in **Layout** and pick a border style under **Frame**. A frame can have a title in its border, and its own colors. It counts to the size of the picture.

<p align="center">
  <img src="images/layout-editor.png" width="800" alt="The Layout page of Settings with the start screen as pieces you can drag, the temple art selected">
</p>

The **Text art** page has a library of pieces, and turns your own SVG, PNG, JPEG, WebP, GIF or BMP images into characters. Search it by name, or filter it by kind, size and theme.

26 pictures move:

- Aquarium, Cabin at night, Campfire, Cliff waterfall, Coffee, Fireworks, Hourglass, Lighthouse, Mars base, Mars base and pickup, Mars windmill, New Year, Night train, Orbiting planets, Rainy city, Ringed planet, Rocket launch, Rocket lift-off, Sleeping cat, Temple lake and Windmill.
- As animated lettering: Decode, Neon sign, Split-flap board, Typewriter and Wave word.

They stand still when your system asks for less motion, and **Let moving text art move** in **Layout** turns the movement off.

### Find a template

**Settings**, **Templates** lists the big scenes first and the basic templates last. Each card has a one-line note, the style of the template and whether it moves.

Search by words from the name, the note or a picture in the template. You can also filter the list:

- **Kind:** built in or yours.
- **Style:** minimal, cards, filled or big art.
- **Motion:** moving or still.

<p align="center">
  <img src="images/templates.png" width="800" alt="The Templates page of Settings: a search field, filters for kind, style and motion, a count of 27 templates and cards for Departures and Launch pad, each with a preview, a note and its buttons">
</p>

## Text boxes

**Settings**, **Text** has 15 ready-made text boxes, among them a system card, a Git cheat sheet, a to-do list and a name plate. Search them by words, or filter them by kind: system, time, commands, personal or decorative.

To add one:

1. Under **Add to**, pick the large, wide, medium or small size.
2. Press **Add to start screen** on the box you want.

The box goes to a free place in the template you use, and you can undo it. If the template is built in, you get a copy with the box in it. A size holds 14 pieces; when it is full, the page says so and adds nothing. Move, resize and rewrite the box in **Layout**.

<p align="center">
  <img src="images/text-boxes.png" width="800" alt="The Text page of Settings: the choice of wide, medium or small size, and ready-made text boxes, among them the System card and Hardware, each with an Add to start screen button">
</p>

### Live readings

On Linux and macOS, the readings, the time and the uptime in a text box refresh every two seconds while the start screen is in view.

On Linux a line can also show processor or graphics use and temperature, network speed, the network total since the system started, or the name of the disk. Pick one for the line in **Layout**. A reading that your computer does not report is left out together with its label.

### Show what a command prints

On Linux and macOS, a line can show the first line of what a command of yours prints:

1. In **Layout**, select the text box, set the line to **Command** and type the command.
2. Open **Settings**, **Commands**, read the command and press **Allow**. Until then the line says that the command is not allowed.

The command runs in your home folder, at most once every 30 seconds in each view, and only while the start screen is in view. After two seconds it is stopped and shows no value. Its line goes away the next time the start screen is arranged, such as when you resize the window. **Take back** ends the permission.

You allow the exact text, so a changed command has to be allowed again. The permission stays on this computer: a template that you import can ask to run a command, but cannot allow it.

## Eight themes

Midnight (the default), Daylight, Organic, Mars, Forest, Ocean, Dusk and Blossom, each with its own art. In **Themes** you can copy one, change its colors, and import or export it as a file.

To change a color, type its hex value in the row, or click the swatch beside it to open the color picker. Drag in the square for how strong and how light the color is, and on the strip for the hue. The picker also has a hex field, the old color beside the new one (click the old one to go back), the colors of the theme and the colors you used last.

The color changes as you drag, and one undo takes back a whole drag. **Esc** goes back to the old color; a click outside the picker keeps the new one. With the keyboard, **Tab** moves between the parts of the picker, and the arrow keys change the square and the strip, in bigger steps with **Shift**.

<p align="center">
  <img src="images/start-organic.png" width="800" alt="The Organic theme, warm and light, with leaves drawn in dots and a rounded information box">
</p>

## Tabs and splits

Split a tab right or down, each view with its own shell. Click a view to use it and drag a divider to resize it. **Window** in Settings sets the border style.

<p align="center">
  <img src="images/splits.png" width="800" alt="One tab split into three views: a source file on the left, git log at the top right and another file at the bottom right">
</p>

To close a tab, click its close mark or middle-click it. To rename one, right-click it.

## The `/` menu

<p align="center">
  <img src="images/commands.png" width="800" alt="The command menu open below the prompt, listing commands such as /new, /split right, /theme and /plugins with their shortcuts">
</p>

The menu works in bash, zsh, Command Prompt and PowerShell. It never opens while a program such as `vim` runs, and a path such as `/usr/bin/ls` goes to your shell unchanged.

## Suggestions while you type

At a prompt, templebash shows the rest of a command from your history in gray after the cursor, and lists what can come next: commands, subcommands, options, files and folders, and earlier lines. Right takes the gray text. Down enters the list, where Enter or Tab puts a line on the command line. Nothing is run until you press Enter again.

The list is a box at the cursor or a table below the line, and you can turn each off in **Settings**, **Suggestions**. It takes a shell that marks its prompt: bash, zsh, fish, PowerShell or Command Prompt. templebash only reads your history file. It writes no history and sends none anywhere.

## Plugins, MCP servers and skills of your agents

`/plugins`, `/mcp` and `/skills` turn the view you typed them in into a screen for the coding agents on your computer. Add an agent to the command, such as `/mcp gemini`, to go straight to it. Esc goes back a step and then gives you your shell back, as you left it. Other views keep working meanwhile.

- **Plugins.** See what is installed, search every marketplace, add, remove, update and turn plugins on and off, and manage marketplaces.
- **MCP servers.** Pick an agent to see its saved servers without starting them. Add a server by filling in a form or pasting JSON, and tick the agents that get it. Values of keys are never shown.
- **Skills.** See what is installed, and install a skill from a folder or a git address. You see its source and every file first.

| Agent | Plugins | MCP servers | Skills |
|---|---|---|---|
| Claude Code | yes | yes | yes |
| Codex | yes, updates in Codex | yes | in Codex |
| Gemini CLI | by address or folder | yes | yes |
| Antigravity | by address or folder, updates in Antigravity | yes | yes |
| Copilot CLI | by address or folder | yes | yes |
| Grok | in Grok | yes | yes |
| Devin | in Devin | yes | yes |
| Cursor | in Cursor | yes | in Cursor |

Marketplaces, checking a server and signing in to it work for Claude Code and Codex. Turning a server on or off works for Codex. For the other agents, the screen says where to do it.

templebash drives the agents on your computer. The setup can install Claude Code; you install the others yourself, and each appears only once you have. **Claude account: sign in** runs `claude auth login` in a new tab, so templebash never sees your password.

## Also

- **Full-screen programs** such as `vim`, with colors and mouse input.
- **Selection and scrollback.** Drag to select, double-click a word, triple-click a line, and scroll back through 10,000 lines, with the wheel or the scrollbar. **Scroll speed** in **Settings**, **Window** goes from 0.25x to 4x.
- **Safe paste and close.** templebash asks before it pastes several lines into a program that would run them one by one, and before it closes a view that is running a program.
- **Cursor and window.** Choose the cursor's shape, blink, glide and trail, or an effect that takes the place of glide and trail: Sweep (the default), Fire, Ice or Forest. Effects follow the speed setting and are off when your system asks for reduced motion. Set text size and, where your system supports it, transparency and blur.

## Settings and log

Change settings in the Settings window. They are saved to `settings.json`.

While the start screen is still in view, a change to its template, text boxes or layout shows on it at once. On Windows the open start screen does not change. Open a new window to see the change.

| System | Folder that holds `settings.json` and `templebash.log` |
|---|---|
| Linux | `~/.config/templebash/`, or `$XDG_CONFIG_HOME/templebash/` if you set it |
| macOS | `~/Library/Application Support/templebash/` |
| Windows | `%APPDATA%\templebash\` |

`templebash.log` holds the reason for the last failed start, or the last problem with `settings.json`, such as a start screen of yours with a name in it that templebash does not know. There is no such file until something goes wrong.

**Settings**, **Window** picks the default shell: the system's, one found on this computer (on Windows that includes WSL distributions), or a program by its path. New tabs, splits and windows use it. Views already open keep theirs.

**Settings**, **Suggestions** has a switch, **Show the rest of the command in gray**, and for wide, medium and small views a choice of how the list of what comes next shows: **Popover**, a box at the cursor; **Strip below the line**, a table over the full width; or **Off**. Unchanged, the switch is on, wide and medium views use a popover and small views a strip.

In **Settings**, **Layout**, the **Start screen** box has **Keep the start screen when the screen is cleared** and **Hide what shell files print at the start**. Both are on unless you turn them off.

The keys are in [Keyboard shortcuts](shortcuts.md), and what does not work yet in [Known limits](known-limits.md).
