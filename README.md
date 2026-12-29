<p align="center">
  <img src="docs/images/icon.svg" width="96" alt="templebash icon: a temple drawn in green blocks with an amber cursor in the doorway">
</p>

<h1 align="center">templebash</h1>

<p align="center">A terminal for Linux, Windows and macOS with tabs, split views, five themes and a start screen you can draw yourself.</p>

templebash runs the shell that is already on your computer. Around it you get a start screen made of text art, a `/` command menu, and a Settings window for the parts you would otherwise edit by hand.

**0.4.0 is a pre-release and the first download.** The files are not signed. It has been tried by hand only on Linux; automatic tests run on Linux, Windows and macOS. Read the [known limits](#known-limits) before you rely on it.

<p align="center">
  <img src="docs/images/start-midnight.png" width="800" alt="The Midnight theme with its start screen: a temple drawn in characters beside boxes for hardware, software and session, above the prompt">
</p>

## Download and install

Download a file from the [releases page](https://github.com/imhasnainizhar/templebash/releases). Pre-releases are marked as such.

| System | File |
|---|---|
| Linux x86_64 | `templebash-0.4.0-linux-x86_64.tar.gz` |
| Debian and Ubuntu x86_64 | `templebash_0.4.0_amd64.deb` |
| Windows 10 22H2 or later, x86_64 | `templebash-0.4.0-windows-x86_64-setup.exe` |
| Windows, without installing | `templebash-0.4.0-windows-x86_64.zip` |
| macOS 13 or later, Apple silicon and Intel | `templebash-0.4.0-macos-universal.dmg` |
| macOS, plain zip | `templebash-0.4.0-macos-universal.zip` |

**The files are not signed by a paid certificate.** Windows and macOS cannot tell who made them, and warn you the first time. [Check your download](#check-your-download) first.

### Linux

You need X11 or Wayland. The release notes name the oldest glibc version the files run on.

With the `.tar.gz`, these commands install templebash for your user only, under `~/.local`, and add it to your app menu:

```sh
tar -xzf templebash-0.4.0-linux-x86_64.tar.gz
cd templebash-0.4.0-linux-x86_64
./install.sh
```

To try it without installing, run `./templebash` in that folder. To remove an installed copy, run `./install.sh --uninstall`.

With the `.deb`:

```sh
sudo apt install ./templebash_0.4.0_amd64.deb
```

### Windows

1. For Linux commands, install [Git for Windows](https://git-scm.com/download/win) first.
2. Run `templebash-0.4.0-windows-x86_64-setup.exe`.
3. When Windows says **Windows protected your PC**, choose **More info**, then **Run anyway**.
4. Open templebash from the Start menu.

The setup program installs for your user only and needs no administrator. It can also add templebash to your PATH. To remove it, open **Settings**, **Apps**, **Installed apps**.

To run it without installing, extract the whole `.zip` and double-click `templebash.exe`. Windows shows the same warning.

### macOS

1. Open the `.dmg` and drag `templebash.app` onto **Applications**. With the `.zip`, unzip it and move the app there.
2. Open templebash once. macOS blocks it. Close the warning.
3. Open **System Settings**, then **Privacy & Security**. Scroll to **Security** and click **Open Anyway**. The button stays for about an hour after step 2.
4. Confirm with your password.

To remove it, move the app to the Trash.

### Check your download

Each release has a `SHA256SUMS.txt` file. Put it in the same folder as your download.

On Linux:

```sh
sha256sum -c SHA256SUMS.txt --ignore-missing
```

On macOS:

```sh
shasum -a 256 -c SHA256SUMS.txt --ignore-missing
```

On Windows, in PowerShell, compare the output with the line for your file in `SHA256SUMS.txt`:

```powershell
Get-FileHash .\templebash-0.4.0-windows-x86_64-setup.exe -Algorithm SHA256
```

## First steps

1. **Open templebash.** A short setup asks for a theme and a start screen, and shows where to get Claude Code. You can skip any step.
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

On Windows with WSL, you can run a WSL distribution instead. Set it in [`settings.json`](#settings-and-log).

## What you can do

### Start screen and text art

The start screen shows in the first view of a new window. Six templates come built in, and the **Layout** editor in Settings lets you drag, resize, add and remove its pieces.

<p align="center">
  <img src="docs/images/layout-editor.png" width="800" alt="The Layout page of Settings with the start screen as pieces you can drag, the temple art selected">
</p>

The **Text art** page has a library of pieces, and turns your own SVG, PNG, JPEG, WebP, GIF or BMP images into characters.

### Five themes

Midnight (the default), Daylight, Organic, Mars and Forest, each with its own art. In **Themes** you can copy one, change its colors, and import or export it as a file.

<p align="center">
  <img src="docs/images/start-organic.png" width="800" alt="The Organic theme, warm and light, with leaves drawn in dots and a rounded information box">
</p>

### Tabs and splits

Split a tab right or down, each view with its own shell. Click a view to use it and drag a divider to resize it. **Window** in Settings sets the border style.

<p align="center">
  <img src="docs/images/splits.png" width="800" alt="One tab split into three views: a source file on the left, git log at the top right and another file at the bottom right">
</p>

To close a tab, click its close mark or middle-click it. To rename one, right-click it.

### The `/` menu

<p align="center">
  <img src="docs/images/commands.png" width="800" alt="The command menu open above the prompt, listing commands such as /new, /split right, /theme and /plugins with their shortcuts">
</p>

The menu needs bash or zsh. It never opens while a program such as `vim` runs, and a path such as `/usr/bin/ls` goes to your shell unchanged.

### Claude and Codex plugins

`/plugins claude` and `/plugins codex` open a page for each tool's plugins. You can add, remove, turn on and turn off plugins, and update Claude plugins. Codex appears only when you have installed it.

templebash drives the tools you installed; it installs neither of them. **Sign in Claude Code** runs `claude auth login` in a new tab, so templebash never sees your password.

### Also

- **Full-screen programs** such as `vim`, with colors and mouse input.
- **Selection and scrollback.** Drag to select, double-click a word, triple-click a line, and scroll back through 10,000 lines.
- **Safe paste and close.** templebash asks before it pastes several lines into a program that would run them one by one, and before it closes a view that is running a program.
- **Cursor and window.** Choose the cursor's shape, blink, glide and trail. Set text size and, where your system supports it, transparency and blur.

## Keyboard shortcuts

| To | Linux and Windows | macOS |
|---|---|---|
| Open a tab | Ctrl+Shift+T | Command+T |
| Open a window | Ctrl+Shift+N | Command+N |
| Split right | Ctrl+Shift+R | Command+D |
| Split down | Ctrl+Shift+D | Command+Shift+D |
| Move to another view | Ctrl+Shift+arrow keys | Command+Option+arrow keys |
| Swap views | Ctrl+Shift+Alt+arrow keys | Command+Option+Shift+arrow keys |
| Resize a view | Ctrl+Alt+arrow keys | Command+Control+arrow keys |
| Close the view, or the tab if it has one view | Ctrl+Shift+W | Command+W |
| Go to tab 1 to 9 | Ctrl+Shift+1 to Ctrl+Shift+9 | Command+1 to Command+9 |
| Go to the next or previous tab | Ctrl+Tab, Ctrl+Shift+Tab | Ctrl+Tab, Ctrl+Shift+Tab |
| Open Settings | Ctrl+Shift+S | Command+, |
| Open the plugin pages | Ctrl+Shift+P | Command+Shift+P |
| Open the menu | Shift+F10 or the Menu key | Shift+F10 |
| Copy | Ctrl+Shift+C | Command+C |
| Paste | Ctrl+Shift+V | Command+V |
| Make text bigger or smaller | Ctrl+=, Ctrl+- | Command+=, Command+- |
| Reset the text size | Ctrl+0 | Command+0 |
| Scroll one page | Shift+PageUp, Shift+PageDown | Shift+PageUp, Shift+PageDown |
| Jump to the start or end of scrollback | Shift+Home, Shift+End | Shift+Home, Shift+End |
| Quit | Close the window | Command+Q |

**Shortcuts** in Settings changes the ones for tabs, windows, views, copy, paste, Settings and plugins.

Alt keys stay with your shell, so Alt+D, Alt+T and the others edit the command line as usual. Some Linux desktops use Ctrl+Alt+arrow keys for workspaces, and then templebash does not receive them. Full-screen programs receive Shift+PageUp, PageDown, Home and End themselves. When a program uses the mouse, hold Shift to select text or to open the menu.

## Settings and log

Change settings in the Settings window. They are saved to `settings.json`.

| System | Folder that holds `settings.json` and `templebash.log` |
|---|---|
| Linux | `~/.config/templebash/`, or `$XDG_CONFIG_HOME/templebash/` if you set it |
| macOS | `~/Library/Application Support/templebash/` |
| Windows | `%APPDATA%\templebash\` |

`templebash.log` holds the reason for the last failed start.

The window has no control for the shell. To run a WSL distribution on Windows, close templebash and set `shell` in `settings.json`, with the name that `wsl -l` shows:

```json
{
  "shell": { "wsl": "Ubuntu" }
}
```

If the file already exists, change its `"shell"` line only.

## Known limits

- The files are unsigned, so Windows and macOS warn you.
- Windows and macOS have not been tried by hand. Only the automatic tests run there.
- A built-in Bash and GNU tools are not in this version.
- The setup does not install Claude Code. It links to Anthropic's install page.
- The `/` menu works in bash and zsh, not in other shells.
- On Windows, the `/` menu stays closed while a background job runs.
- In Command Prompt and PowerShell, templebash does not see built-in commands as running, so it can close without asking.
- On Windows, the paste question can stay off after a program ends without switching bracketed paste off.
- With WSL, templebash always asks before it closes a view, and the `/` menu needs a distribution whose shell sends prompt marks.
- Plugin changes can fail when npm's global folder is on a Windows network share.
- Some SVG images are refused: those with filter effects, patterns, markers or text references, clip paths or masks inside each other, two elements with the same ID, a path with more than 50,000 segments, or very many elements.

## Build from source

You need [Rust through rustup](https://rustup.rs) and Git. The repository's `rust-toolchain.toml` selects Rust 1.100.1.

- **Debian and Ubuntu:** `sudo apt install build-essential git` gives you the compiler tools.
- **macOS:** install the Xcode command line tools with `xcode-select --install`.
- **Windows:** install the Visual Studio C++ build tools when rustup asks for them.

```sh
git clone https://github.com/imhasnainizhar/templebash.git
cd templebash
rustup toolchain install
cargo build --release --locked -p tb-app
./target/release/templebash
```

On Windows, the program is `target\release\templebash.exe`. Run the tests with `cargo test --workspace --locked`.

To run a build on Linux, the system needs the usual desktop libraries for X11 or Wayland, `libxkbcommon`, and OpenGL or Vulkan.

[CHANGELOG.md](CHANGELOG.md) lists what each version added.

## Privacy

templebash has no account, no tracking and no network code of its own. Programs you run in it, including the plugin tools, use the network as usual.

## License

templebash is under the [MIT License](LICENSE). The built-in JetBrains Mono font is under the SIL Open Font License, and its text comes with every download.
