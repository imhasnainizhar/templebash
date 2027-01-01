In templebash @LABEL@, the start screen has layouts made for big windows, and theme colours have a real colour picker. templebash is a Bash-like terminal with customizable themes, split views and a start screen you can design. The files are not signed. Automatic tests run on Linux, Windows and macOS. **Windows has not been tried by hand yet**. If something is wrong on your computer, please [open an issue](https://github.com/imhasnainizhar/templebash/issues).

## New since 1.1.0

- **A Large size for big windows**, from 160 columns on. The 17 bigger built-in templates have their own Large layout, so a big window looks like its canvas in Settings, Layout.
- **As in this window** in Settings, Layout shows the start screen laid out as in the open window, with sample values in its text.
- **A colour picker** for theme colours and the cursor colour, with a hex value, the colours of the theme and the last ones used. One drag is one undo step, and Esc goes back.
- **Plugins, MCP servers and skills:** turning something off or removing it no longer waits behind lists that are still loading, Cancel stops only that change, and the list is up to date right after it.

These were checked with automatic tests and test pictures, not yet by hand in the finished app. Your own copies of built-in templates stay as they are. To get the new Large layout, make a new copy.

## What is in it

- Tabs, windows and split views, with a `/` command menu and a right-click menu.
- Eight themes and a start screen made of text art, with a layout editor. Your own images can be turned into characters, resized and cropped.
- Suggestions while you type, from your history and what can come next.
- Cursor effects: Sweep, Fire, Ice and Forest.
- `/plugins`, `/mcp` and `/skills` open screens for Claude Code, Codex, Gemini CLI, Antigravity, Copilot CLI, Grok, Devin and Cursor. [Not every agent has all three](https://github.com/imhasnainizhar/templebash/blob/v@LABEL@/docs/guide.md#plugins-mcp-servers-and-skills-of-your-agents).
- A first-run setup that can install Claude Code, and WSL on Windows, when you tick their boxes.
- No account and no tracking.

It runs the shell on your computer. On Windows that is bash from Git for Windows if it is installed, else Command Prompt. You can pick another one in Settings, Window. A built-in Bash is not in this version.

The [changelog](https://github.com/imhasnainizhar/templebash/blob/v@LABEL@/CHANGELOG.md) has the full list.

## Download

| System | File | To open it |
|---|---|---|
| Linux x86_64 | `templebash-@LABEL@-linux-x86_64.tar.gz` | Extract, then run `./templebash`, or `./install.sh` to add it to your menu. |
| Debian, Ubuntu | `templebash_@LABEL@_amd64.deb` | `sudo apt install ./templebash_@LABEL@_amd64.deb` |
| Linux x86_64, AppImage | `templebash-@LABEL@-x86_64.AppImage` | `chmod +x` it, then run it. Without FUSE, add `--appimage-extract-and-run`. |
| Windows 10 22H2 and later | `templebash-@LABEL@-windows-x86_64-setup.exe` | Run it. It installs for your user only, needs no administrator, adds a Start menu entry and can add templebash to PATH. |
| Windows, no install | `templebash-@LABEL@-windows-x86_64.zip` | Extract, run `templebash.exe`. |
| macOS 13 and later | `templebash-@LABEL@-macos-universal.dmg` | Open it, drag `templebash.app` onto Applications. |
| macOS, plain zip | `templebash-@LABEL@-macos-universal.zip` | Unzip, move `templebash.app` to Applications. |

The Linux builds need glibc @GLIBC@ or later, with X11 or Wayland.

`SHA256SUMS.txt` lists the checksum of each file: `sha256sum -c SHA256SUMS.txt --ignore-missing`, or on macOS `shasum -a 256 -c SHA256SUMS.txt --ignore-missing`.

## The warnings you will see

The builds are not signed with a paid certificate, so Windows and macOS cannot tell who made them and warn you. Check the file against `SHA256SUMS.txt` first, then:

- **Windows** says "Windows protected your PC" when you run the setup program or the unzipped `templebash.exe`. Choose **More info**, then **Run anyway**.
- **macOS** blocks the first launch. Open templebash once and close the warning. Then open **System Settings**, **Privacy & Security**, and choose **Open Anyway** (the button stays for about an hour).

To remove it: on Windows, **Settings**, **Apps**, **Installed apps**; on macOS, move the app to the Trash; on Linux, `./install.sh --uninstall` or `sudo apt remove templebash`. Your settings are kept.

## Known limits

- Windows has not been tried by hand yet, and neither have the `/plugins`, `/mcp`, `/skills` and setup screens on any system.
- On Windows, `clear` and Ctrl+L leave a blank screen, and an open start screen does not rearrange, refresh or show a changed template. A text box cannot show what a command prints there.
- Processor, graphics and network readings show on Linux only, and those of NVIDIA and AMD graphics have not been tried on real cards.
- Gemini CLI, Antigravity, Copilot CLI and Devin follow their documents and were never tried with the real programs.
- Suggestions need a shell that marks its prompt, so `sh` and `dash` have none.
- A plugins page that is already open in Claude Desktop may not show a plugin you just added until you open the page again.
- 1.1.0 does not show your templates that have their own Large size, but keeps them in the settings file. 1.0.0 and older do not know the newer settings and can drop them when they save.

[All known limits](https://github.com/imhasnainizhar/templebash/blob/v@LABEL@/docs/known-limits.md)
