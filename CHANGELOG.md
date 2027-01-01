# Changelog

0.4.0 is the first version you can download. Versions 0.1.0 to 0.3.0 are steps on the way to it and were not released.

## 1.2.0

A start screen made for big windows, a colour picker, and a library that keeps up with you.

### Added

- A fourth window size, Large, from 160 columns on. The 17 bigger built-in templates have their own Large layout, with larger text boxes beside larger pictures; the others get one worked out from Wide. Every size can be edited in Settings, Layout.
- Settings, Layout, As in this window: shows the start screen laid out as in the open window, with sample values in its text.
- A colour picker for theme colours and the cursor colour: a field and a hue strip, the hex value, the old colour beside the new one, the colours of the theme and the last ones used. It works with the keyboard.

### Changed

- In a large window with few rows, pictures get lower first, and lettering gets smaller instead of being cut. Where pieces would still be left out, the Wide size is shown if it leaves out fewer.
- In a window of 160 columns or more, Settings, Layout opens on Large.
- One drag of a colour is one undo step, and Esc goes back to the old colour.

### Fixed

- In `/plugins`, `/mcp` and `/skills`, a change no longer waits behind lists that are still loading, and the screen counts the seconds of what runs.
- Cancel stops only the change it names. The lists of other agents stay (#136).
- After a change, the list shows the new state at once, and an older, slow answer no longer replaces it.
- Large lettering made of blocks keeps straight edges when it is resized.

## 1.1.0

Text art fills a wide window.

### Added

- In a wide or maximized window, pictures grow until they reach the edge or the next piece. This is for sizes set to Fill the window.
- Pictures of one height side by side grow together and share the width.
- Settings, Layout, Pictures too tall: for each size, crop a picture that gets too tall, or never crop it.
- Settings, Layout, In a wide window, for a selected picture: the most columns it grows to. Simple drawings, such as the planet, keep their size unless you set this.

### Changed

- Fill the window and Spread out no longer move text boxes apart. They stay where you put them.
- The built-in templates are adjusted to wide windows: Big temple, Panorama, Magazine, Launch pad and three of the Galleries fill them with their main picture, and New Year's picture grows without being cropped.
- Gallery launch night, Gallery night shift and Magazine show their pictures in an even grid beside a column of text.
- The sea in Lighthouse watch goes from edge to edge, and its readings stand under it.
- Neon street shows the theme in its strip where the date ran on to a second line.

### Fixed

- Art placed above text boxes no longer jumps beside them when the window is maximized.
- A setting that a newer version added is kept when an older version saves the settings file. Before, it went back to its default. This works from this version on; 1.0.0 and older still drop such settings (#200).

## 1.0.0

The first stable release.

### Added

- Fireworks, a picture that moves: rockets burst over a city with homes and a park, with drones in the sky.
- New Year, a picture that moves: drones write 2027 over homes and a park, under the words MAKE. BREAK. SHIP.
- A New Year template, first in the list, with that picture on top and boxes about this computer and the day below. There are 28 templates now.
- On Linux, text boxes can show processor and graphics use and temperature, network speed and totals, and the name of the disk. A value that your computer does not report is left out.
- On Linux and macOS, readings, the time and the uptime refresh every two seconds while the start screen is in view.
- On Linux and macOS, a line of a text box can show what a command of yours prints. The command runs only after you allow its exact text in Settings, Commands, and a template from someone else never brings that permission with it.
- A scrollbar in views, splits, plugin screens, Settings and menus, in the colors of the theme (#163).
- A scroll speed from 0.25x to 4x, in Settings, Window (#162).
- In a narrow window or split, a text box that would be squeezed moves to a new row. Settings, Layout, Narrowest text box sets the width at which it moves, from 12 to 60 columns; 24 is the default.
- A picture too wide for the window gets smaller, and is then cropped around its best point, the part that should stay in view. For your own pictures, choose that part with Keep in view on the Text art page.

### Fixed

- The GPU on the start screen has a short name on Linux, such as `AMD Radeon RX 6700 XT`, not the whole line of `lspci`.
- A start screen written by hand may name its live values `terminal_size`, `theme_name` and `color_dots`, with the underscore.
- When the start screen or theme you chose has a name in it that templebash does not know, a message says which one. Before, the default showed without a word.
- `templebash.log` also records problems with the settings file, not only a failed start.
- zsh with a theme that rebuilds the prompt, such as powerlevel10k, keeps the `/` menu, suggestions and the start screen on `clear` after the first command (#191).
- After `source ~/.bashrc` or `exec bash`, an idle bash is no longer taken to be running a command, so closing the view does not ask (#141).
- In bash, your own DEBUG trap no longer runs for templebash's commands at the prompt, so command timers do not count the time spent there and tab titles do not show those commands (#142).
- A bash prompt that shows the status of each part of a pipe sees every part, not only one (#143).
- In bash, an ERR trap fires once for one failed command, not three times (#144).
- Copying up to the end of a wrapped line with Chinese, Japanese or Korean text no longer adds a wrong character (#108).
- Dragging a selection past the right edge of a view takes the last character, also when you drag on into the next view (#111).
- Closing a tab gives the shell up to three seconds to run its exit commands and save its history (#109).
- Ctrl with `[`, `]` or `\` typed with AltGr, as on a German keyboard, now works. Except on Windows, Ctrl+Alt with a letter of another alphabet, such as Russian, now reaches the program as a shortcut (#112).
- A command with two spaces in it is remembered whole for suggestions, not cut off at them (#178).
- A script that you make executable after templebash has seen it is now suggested (#173).
- Borders, rules and bars no longer break into dashes when the window is see-through (#149).
- In the Midnight theme the cursor shows on reverse-video text (#198).
- Gallery filmstrip, Gallery launch night and Gallery triptych stay together in windows 60 to 75 columns wide. Pictures in your own templates also shrink when they would collide in a narrow window (#185).
- In Layout, undo in a text field stays in that field, so it no longer copies another box's title into the selected box (#187).
- Making a picture narrower in a small window size no longer makes it bigger (#188).
- A cropped picture gets the size you type. Number fields in Layout now apply when you press Enter or leave the field (#189).
- With templebash running twice, changing one window, cursor, split line or suggestion setting no longer undoes another one changed in the other copy (#123).
- A cursor effect added by a later version no longer makes this one treat the whole settings file as damaged. It uses the default effect and keeps the rest (#199).
- A skills folder linked to another, such as Claude Code's to the shared one, is listed once, removing a skill there says who else loses it, and you can tick only Claude Code to add one. Adding for all agents through a link to a missing folder also works (#88).
- A project's `.codex/config.toml` that only turns a server off no longer stops you from seeing and changing your Codex servers (#97).
- Turning a Codex server on or off changes the file of the row you picked. Turning off your own no longer writes to the project's shared file (#98).
- A bad server entry or a byte order mark in a project's `.mcp.json` no longer hides every Claude Code server and blocks all changes (#99).
- In a subfolder of a project, `/mcp` shows the project's Claude Code and Codex servers, and changes them in the file where they are (#100).
- After `cd`, `/mcp` works on the new folder, so a server is no longer added to the project you left (#129).
- A key written as `NAME=value` in front of a server's command is no longer shown on the screen: it becomes a hidden variable, and a command pasted as one line is split into its parts. A tool's error also hides the keys of servers that are not in the list (#134).
- `/` and Enter in a history search, such as the one of Ctrl+R, go to the shell and no longer open the `/` menu (#115).
- A tab in the folder `/` is named `/`, not left without a name (#116).
- A change of theme shows on the open start screen at once, except on Windows (#179).
- In bash and zsh, after Tab hands a word to the shell, the suggestion list stays away until you type the next letter (#184).
- The first window opens in the folder that you started templebash from. From the desktop's menu it still opens in your home folder (#202).
- In a text box, a long label that is cut keeps a space before its value.

## 1.0.0-beta.3 (beta)

### Added

- Five start screen templates: Departures, Launch pad, Neon street, Waterfall and Lighthouse watch.
- Four Gallery templates with framed, titled pictures and text: Gallery filmstrip, Gallery launch night, Gallery triptych and Gallery night shift. There are 27 templates now.
- Fifteen more moving pictures, some of them animated lettering. There are 24 now.
- In Control room, a pickup truck drives past the Mars base, in wide and medium windows. In Panorama, the smoke, light, stars and trees around the cabin move.
- Picture frames. In Settings, Layout, give a picture a border, a title in the border and colors.
- Template search, with filters by kind, style and motion, and a one-line note on each template card.
- A Text page in Settings with 15 ready-made text boxes to search, filter and add to the start screen.
- A Linux AppImage for x86_64, `templebash-1.0.0-beta.3-x86_64.AppImage`, that runs without installing.

### Changed

- Gallery filmstrip takes the place of the old Gallery, also where you had that in use. A built-in Panorama or Control room that you had chosen shows its new design. Copies you made of these three stay as they were.
- The list of templates starts with the big scenes. The 11 basic templates come last.
- A change to the template, text boxes or layout shows on the open start screen at once. On Windows, open a new window to see it.

### Fixed

- From 100 to 111 columns, Moon valley and Big wordmark keep their boxes beside the picture.

## 1.0.0-beta.2 (beta)

### Added

- Suggestions while you type, in bash, zsh, fish, PowerShell and Command Prompt. The rest of a command from your history shows in gray after the cursor, with a list of what can come next. Settings, Suggestions sets the list as a popover, a strip below the line or off, for wide, medium and small views.
- Cursor effects: Sweep, Fire, Ice and Forest. They are off when your system asks for reduced motion.
- Four filled start screen templates: Panorama, Control room, Magazine and Gallery. There are nineteen templates now.
- Resize and crop pictures freely. In Settings, Layout, drag an edge or a corner of a picture and see it change as you drag. A corner keeps the proportions unless you hold Shift.
- The Mars base sends radio waves from its antenna, and the ringed planet turns, in Control room and Magazine.
- Ten detailed scenes, among them the temple, an ocean wave and a night city. A larger size of one is drawn from a detailed master.

### Changed

- The cursor uses the Sweep effect by default. An effect takes the place of glide and trail, so if you had either on, you get Sweep until you set Effect to None in Settings.

### Fixed

- `clear` and Ctrl+L keep the start screen (#157). You can turn this off in Settings, Layout. On Windows, and in a shell that sends no prompt marks, they still leave a blank screen.
- Ctrl+Backspace deletes the previous word in bash, zsh and fish (#158).
- Four or more lines that your shell files print at the start are hidden, and a gray notice says so. You can turn this off in Settings, Layout. On Windows they are not hidden.
- A warning tells you when a program started by your shell files has taken over a view. It names the program on Linux.
- Variables that other terminals leave behind no longer reach your shell.

## 1.0.0-beta.1 (beta)

### Added

- Three themes: Ocean (dark blue-teal with aqua), Dusk (dark violet with coral) and Blossom (light rose with raspberry).
- Four pieces of text art that move: Campfire, Night train, Windmill and Orbiting planets, each in a large and a small size.

### Fixed

- Agents installed with npm, nvm or Homebrew are found, and start, when templebash is opened from the desktop. It now asks your shell for its `PATH` once at each start.
- On a Mac, `@ [ ] { } | \` and other ASCII characters that your keyboard makes with Option can be typed at the prompt and in programs.
- zsh reads your files when `~/.zshenv` sets `ZDOTDIR` only if it is empty.
- Removing a Codex or Grok server keeps your own comments in a `config.toml` with Windows line endings.

## 0.7.0 (pre-release)

### Added

- Crop text art and your own pictures. In Settings, Layout, turn on Crop the picture, then drag an edge to cut it or drag the picture to choose the part that shows.
- Three start screen templates with large text art: Big temple, Moon valley and Big wordmark.
- Three pieces of text art that move: Aquarium, Rainy city and Lighthouse. They stand still when your system asks for less motion, and you can turn the movement off in Settings, Layout.
- Three minimal pieces of text art: Cup of tea, Paper boat and Two peaks.
- Search the text art, and filter it by kind, size and theme, on the Text art page and in Layout.
- Choose where a start screen stands in a wide window: at the left, in the middle, or spread out.

### Changed

- The built-in templates stay at the left edge in a window of any width, with the text art first and the boxes after it. Art right and Art below keep their order. Templates of your own stay as they were.
- The Forest theme starts with the Art left template.

### Fixed

- Shaded blocks in the first column of the start screen looked different from the ones beside them.

## 0.6.0 (pre-release)

### Added

- Start screens have a wide, a medium and a small size. Each has its own alignment, box sizes, text and art, and you edit each one in Settings, Layout. A size you have not edited follows the wide one.
- On Linux and macOS the start screen rearranges while you resize the window or a split, also after commands have run.
- Six more start screen templates: Three columns, Side note, Small card, Twin cards, Art below and Dashboard. All twelve are arranged for the three sizes.
- `/plugins` and `/mcp` also work with Gemini CLI, Antigravity and Copilot CLI, and `/mcp` with Grok, Devin and Cursor. An agent shows once it is installed. What templebash cannot do for an agent, it says where to do instead.
- `/skills` lists the skills of your agents, installs one from a folder or a git address, and removes one. It shows the source and every file before it installs anything.
- Add one plugin or MCP server to several agents at once. Each agent gets its own result.
- Add MCP servers by pasting JSON. You review each server before it is saved.
- Add a plugin to Gemini CLI, Antigravity or Copilot CLI by its git address or folder.
- MCP servers over SSE, for the agents that take them.

### Changed

- `/plugins` opens on the Installed tab.
- `/mcp` first asks for the agent, then shows only that agent's servers.
- Built-in themes start with new default templates. A template you chose or edited stays as it was.

## 0.5.0 (pre-release)

### Added

- `/plugins` and `/mcp` turn the view you typed them in into a screen for plugins and MCP servers of Claude Code and Codex. Leaving it gives your shell back as it was.
- Plugins: search every marketplace by name and description, open a plugin for its details, and add, update and remove marketplaces.
- MCP servers: list the saved ones without starting them, check them, add and remove them, sign in to them, and turn Codex servers on and off. Values of keys are never shown.
- Setup can install Claude Code, and WSL on Windows, when you tick their boxes. It installs Git when it is missing.
- Settings, Window picks the default shell, including WSL distributions on Windows.
- The `/` menu, and the question before a view with a running program closes, work in Command Prompt and PowerShell.

### Changed

- The Plugins page of Settings is gone. The plugin screen replaces it.
- Only one plugin or MCP change runs at a time, and closing a view, tab or window asks while one runs.

### Fixed

- A token or password in a marketplace address is no longer shown.
- Turning a Codex plugin on or off keeps what another program wrote to Codex's settings at the same moment.
- The boxes of Settings, Window fit a narrow window.

## 0.4.1 (pre-release)

### Fixed

- Windows shows the templebash icon in the title bar, the taskbar and Alt-Tab, not a blank program icon.
- X11 desktops get the window icon from the program itself, installed or not.
- The Linux install script refreshes the icon cache, so an old cache no longer hides the new icon.

### Changed

- The Linux package and desktop entry, the Windows setup program and shortcut, the file properties of `templebash.exe` and `templebash --help` describe templebash as "A Bash-like terminal with customizable themes, split views and a start screen you can design."

## 0.4.0 (pre-release)

### Added

- A first-run setup for the theme and the start screen, with a link to get Claude Code. `/setup` runs it again.
- Six start screen templates, among them art with three information boxes.

### Fixed

- templebash recovers when the graphics device is lost.
- A program's output can no longer make templebash open a folder on a network server.
- Without a home folder, templebash saves nothing instead of writing to a shared temporary folder.
- The paste question shows every line, including lines that end in a carriage return only.
- Closing during a plugin change asks first.

## 0.3.0

- Your own images, SVG included, turned into text art.
- A library of text art pieces in Settings.
- Pages for Claude and Codex plugins, and Claude Code sign-in.

## 0.2.0

- Split views, with draggable dividers and six border styles.
- The `/` command menu and the right-click menu.
- A Settings window with a start screen layout editor, themes, cursor, window and shortcuts.

## 0.1.0

- A terminal for Linux, Windows and macOS with tabs, windows, selection and scrollback.
- Five themes and an animated cursor.
- A start screen drawn in text.
