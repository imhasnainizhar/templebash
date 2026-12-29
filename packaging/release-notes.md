templebash @LABEL@ is a pre-release and the first download. The files are not signed. It has been tried by hand only on Linux; automatic tests run on Linux, Windows and macOS.

## What is in it

- Tabs, windows and split views, with a `/` command menu and a right-click menu.
- Five themes, a start screen made of text art with a layout editor, and your own images turned into characters.
- A Settings window, a first-run setup, and pages for Claude and Codex plugins.

It runs the shell on your computer. On Windows that is bash from Git for Windows if it is installed, else Command Prompt. A built-in Bash is not in this version.

The [changelog](https://github.com/imhasnainizhar/templebash/blob/v@LABEL@/CHANGELOG.md) has the full list.

## Download

| System | File | To open it |
|---|---|---|
| Linux x86_64 | `templebash-@LABEL@-linux-x86_64.tar.gz` | Extract, then run `./templebash`, or `./install.sh` to add it to your menu. |
| Debian, Ubuntu | `templebash_@LABEL@_amd64.deb` | `sudo apt install ./templebash_@LABEL@_amd64.deb` |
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

- Windows and macOS have not been tried by hand.
- The setup does not install Claude Code. It links to Anthropic's install page.
- The `/` menu works in bash and zsh, not in other shells.
- On Windows, the `/` menu stays closed while a background job runs.
- In Command Prompt and PowerShell, templebash does not see built-in commands as running, so it can close without asking.
- On Windows, the paste question can stay off after a program ends without switching bracketed paste off.
- With WSL, templebash always asks before it closes a view, and the `/` menu needs a distribution whose shell sends prompt marks.
- Plugin changes can fail when npm's global folder is on a Windows network share.
- Some SVG images are refused: those with filter effects, patterns, markers or text references, clip paths or masks inside each other, two elements with the same ID, a path with more than 50,000 segments, or very many elements.
