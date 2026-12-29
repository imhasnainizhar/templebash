<p align="center">
  <img src="docs/images/icon.svg" width="96" alt="templebash icon: a temple drawn in green blocks with an amber cursor in the doorway">
</p>

<h1 align="center">templebash</h1>

<p align="center">A terminal for Linux, Windows and macOS that runs a real shell, with tabs, split views, themes and an animated cursor.</p>

This is an early version, **0.1.0**. The basics work. A Settings screen and other planned features are [not built yet](#what-is-coming).

<p align="center">
  <img src="docs/images/shell.png" width="800" alt="templebash on a near-black theme, showing coloured output from ls, git status, git log and grep, with the current folder in the bottom line">
</p>

## What works today

- **A real shell.** On Linux and macOS it is your own shell. On Windows it is bash from Git for Windows.
- **Tabs and windows.** Open them from the keyboard. You can also open, switch and close tabs with the mouse.
- **Split views.** Split a tab right and down, each view with its own shell. Click a view to use it, and drag a divider to resize.
- **Full-screen programs** such as `vim`, with colors and mouse input.
- **Selection and scrollback.** Drag to select, double-click a word, triple-click a line, and scroll back through 10,000 lines.
- **Safe paste and close.** templebash asks before it pastes several lines into a program that would run them one by one. It also asks before it closes a tab that is running a program, except in the Windows command prompt.
- **Five themes:** Midnight (the default), Daylight, Organic, Mars and Forest.
- **An animated cursor** that glides, blinks and leaves a short trail. The animation turns off if your system asks for reduced motion.
- **Text zoom and window transparency.** Transparency depends on what your system supports.

You choose the theme, cursor and transparency in [a settings file](#settings-and-log).

## Install

Download a file from the [releases page](https://github.com/imhasnainizhar/templebash/releases). Early versions are marked as pre-releases.

| System | File |
|---|---|
| Linux x86_64 | `templebash-0.1.0-linux-x86_64.tar.gz` |
| Debian and Ubuntu x86_64 | `templebash_0.1.0_amd64.deb` |
| Windows 10 22H2 or later, x86_64 | `templebash-0.1.0-windows-x86_64.zip` |
| macOS 13 or later, Apple silicon and Intel | `templebash-0.1.0-macos-universal.zip` |

**The builds are not signed.** Windows and macOS warn you the first time you open them. You can [check your download](#check-your-download) first.

### Linux

You need X11 or Wayland. The release notes name the oldest glibc version the build runs on.

With the `.tar.gz`, this installs templebash for your user only, under `~/.local`, and adds it to your app menu:

```sh
tar -xzf templebash-0.1.0-linux-x86_64.tar.gz
cd templebash-0.1.0-linux-x86_64
./install.sh
```

To try it without installing, run `./templebash` in that folder. To remove an installed copy, run `./install.sh --uninstall`.

With the `.deb`:

```sh
sudo apt install ./templebash_0.1.0_amd64.deb
```

### Windows

1. Install [Git for Windows](https://git-scm.com/download/win) in its default location. It provides bash and the Linux commands.
2. Extract the whole zip.
3. Double-click `templebash.exe`.
4. If Windows says **Windows protected your PC**, click **More info**, then **Run anyway**.

### macOS

1. Unzip the file and drag `templebash.app` into **Applications**.
2. Open templebash once, then close the warning.
3. Open **System Settings**, then **Privacy & Security**. Scroll to **Security** and click **Open Anyway**. The button stays for about an hour after step 2.
4. Confirm with your password.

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

On Windows, in PowerShell, compare the output with the line for the zip in `SHA256SUMS.txt`:

```powershell
Get-FileHash .\templebash-0.1.0-windows-x86_64.zip -Algorithm SHA256
```

## First steps

Open templebash and type a command. Which shell you get depends on your system:

| System | Shell | Good to know |
|---|---|---|
| Linux | The one in `$SHELL` | Your own commands and config files. |
| macOS | The one in `$SHELL`, as a login shell | These are the Mac's own tools for now, so some commands differ slightly from Linux. |
| Windows | Git for Windows bash | Without Git for Windows, the Windows command prompt opens and Linux commands are missing. |

### Keyboard shortcuts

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
| Copy | Ctrl+Shift+C | Command+C |
| Paste | Ctrl+Shift+V | Command+V |
| Make text bigger or smaller | Ctrl+=, Ctrl+- | Command+=, Command+- |
| Reset the text size | Ctrl+0 | Command+0 |
| Scroll one page | Shift+PageUp, Shift+PageDown | Shift+PageUp, Shift+PageDown |
| Jump to the start or end of scrollback | Shift+Home, Shift+End | Shift+Home, Shift+End |
| Quit | Close the window | Command+Q |

Alt keys stay with your shell, so Alt+D, Alt+T and the others edit the command line as usual. Some Linux desktops use Ctrl+Alt+arrow keys for workspaces, and then templebash does not receive them.

Full-screen programs receive the Shift+PageUp, PageDown, Home and End keys themselves. When a program uses the mouse, hold Shift to select text. On macOS, these shortcuts have not been tried by hand on a Mac.

### Settings and log

Settings are a JSON file for now.

| System | Folder that holds `settings.json` and `templebash.log` |
|---|---|
| Linux | `~/.config/templebash/`, or `$XDG_CONFIG_HOME/templebash/` if you set it |
| macOS | `~/Library/Application Support/templebash/` |
| Windows | `%APPDATA%\templebash\` |

The settings file appears the first time you change the text size. To get a file with every setting in it, zoom in once and reset. Close templebash before you edit the file, then start it again.

A short file works too:

```json
{
  "theme": "forest",
  "font_size": 16
}
```

The theme names are `midnight`, `daylight`, `organic`, `mars` and `forest`.

`templebash.log` holds the reason for the last failed start.

## Screenshots

<p align="center">
  <img src="docs/images/editor.png" width="800" alt="vim in templebash editing a Rust file, with line numbers, syntax colors and two tab names in the top line">
</p>
<p align="center"><em>Full-screen programs such as vim run inside a tab.</em></p>

<p align="center">
  <img src="docs/images/splits.png" width="800" alt="templebash split into three views: build output on the left, vim at the top right and a shell at the bottom right">
</p>
<p align="center"><em>One tab split into three views. The view in use has the green border.</em></p>

## What is coming

- A start screen with text art
- A Settings screen
- A `/` command menu and a right-click menu
- Management of Claude and Codex plugins
- bash and GNU tools that come with templebash on Windows and macOS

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

Automated tests run on Linux, Windows and macOS. So far the app has been tried by hand only on Linux.

## Privacy

templebash works offline: it has no account, no tracking and no network code of its own. Programs you run in it use the network as usual.

## License

templebash is under the [MIT License](LICENSE). The built-in JetBrains Mono font is under the SIL Open Font License, and its text comes with every download.
