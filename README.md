<p align="center">
  <img src="packaging/icon/templebash.svg" width="128" alt="templebash logo: a green temple made of blocks, with a prompt cursor in its doorway">
</p>

<h1 align="center">templebash</h1>

<p align="center">A terminal you can make beautiful without editing config files, with one place for your coding agents' plugins and MCP servers.</p>

<p align="center">
  <img src="docs/images/demo.gif" width="960" alt="A 20 second tour of templebash: a start screen with a turning ringed planet at the top left and a train rolling by at the bottom right, the list of templates in Settings, a switch from the Midnight to the Organic theme, the MCP servers of Claude Code, and a search through its plugins">
</p>

## Why templebash

I wanted a good-looking terminal, and getting one meant editing text config files, which is not easy. I also had an older problem: I could not manage my MCP servers and plugins from one app.

templebash is my answer to both. You pick and change the look in a Settings window, and you manage the plugins and MCP servers of your coding agents from the terminal itself. It runs the shell that is already on your computer.

## Main features

### Themes

Eight are built in: Midnight, Daylight, Organic, Mars, Forest, Ocean, Dusk and Blossom. Type `/theme` to switch. You can also copy a theme, change its colors, and share it as a file.

### Templates

A template is a ready-made start screen. There are 28, each with a wide, a medium and a small size. Change one in a drag-and-drop editor, or build your own.

| | Midnight | Organic |
|---|---|---|
| **Control room**, with the Mars station | <img src="docs/images/start-mars-midnight.png" width="400" alt="Control room in Midnight, on black: a pickup truck driving past a Mars base with two domes, solar panels and an antenna sending radio waves, beside boxes for system, load and chips"> | <img src="docs/images/start-mars-organic.png" width="400" alt="Control room in Organic, on cream: the same truck, Mars base and boxes in dark, olive and clay colors"> |
| **Magazine**, with four moving pictures | <img src="docs/images/start-train-midnight.png" width="400" alt="Magazine in Midnight, on black: a ringed planet over boxes for system and load, beside a grid of four pictures: a train on a bridge under the moon, a windmill, a waterfall and a temple by a lake"> | <img src="docs/images/start-train-organic.png" width="400" alt="Magazine in Organic, on cream: the same planet, boxes and four pictures in dark, olive and clay colors"> |

### Text art that moves

The pictures are drawn with characters, and 26 of them move: a rocket lifts off, a train rolls, a neon sign flickers. You can turn your own SVG, PNG, JPEG, WebP, GIF or BMP images into still text art, then resize and crop it by dragging.

### Plugin and MCP server libraries for your agents

`/plugins` and `/mcp` open inside the terminal and bring your agents together.

- **Plugins:** see what is installed, search your marketplaces, and add, remove or update plugins.
- **MCP servers:** see each agent's servers, and add one to several agents at once from a form or pasted JSON.
- **Skills:** `/skills` lists and installs those too.

It knows Claude Code, Codex, Gemini CLI, Antigravity, Copilot CLI, Grok, Devin and Cursor. What you can do differs by agent, and some were never tried with the real program. See [what works for each agent](docs/guide.md#plugins-mcp-servers-and-skills-of-your-agents).

### Also in it

- Tabs and split views, each with its own shell
- Suggestions while you type, from your history and what can come next
- Cursor effects: Sweep, Fire, Ice and Forest
- A `/` command menu and a right-click menu

<p align="center">
  <img src="docs/images/splits.png" width="800" alt="One tab split into three views: a source file on the left, git log at the top right and another file at the bottom right">
</p>

## Install

**1.1.0 is the latest release.** Automatic tests run on Linux, Windows and macOS. Windows has not been tried by hand yet, and Linux and macOS were last tried by hand with the third beta. Read the [known limits](docs/known-limits.md) before you rely on it.

Download a file from the [releases page](https://github.com/imhasnainizhar/templebash/releases).

| System | File | To install |
|---|---|---|
| Debian and Ubuntu | `templebash_1.1.0_amd64.deb` | `sudo apt install ./templebash_1.1.0_amd64.deb` |
| Other Linux, x86_64 | `templebash-1.1.0-linux-x86_64.tar.gz` | Extract it and run `./install.sh`. |
| Linux x86_64, without installing | `templebash-1.1.0-x86_64.AppImage` | `chmod +x` the file, then run it. |
| Windows 10 22H2 or later | `templebash-1.1.0-windows-x86_64-setup.exe` | Run it. For Linux commands, install [Git for Windows](https://git-scm.com/download/win) first. |
| macOS 13 or later | `templebash-1.1.0-macos-universal.dmg` | Open it and drag templebash onto **Applications**. |

Windows and macOS warn you the first time, because the files are not signed. [Install, check and remove](docs/install.md) shows how to check your download, open it anyway, run it without installing, and build it from source.

templebash uses the shell of your system: `$SHELL` on Linux and macOS, and bash from Git for Windows, or else Command Prompt, on Windows. You can pick another one in Settings.

## Documentation

- [Guide](docs/guide.md): first steps, every feature, settings and the log
- [Keyboard shortcuts](docs/shortcuts.md)
- [Known limits](docs/known-limits.md)
- [Install, check and remove](docs/install.md), and build from source
- [Changelog](CHANGELOG.md)

## Who made it

templebash is made by two contributors: [Hasnain Izhar](https://github.com/imhasnainizhar), who had the idea and decides what it should do, and [Claude](https://claude.com/claude-code), Anthropic's AI model. Almost all of the code is written by Claude.

## Contributing

Bug reports, ideas and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first, and the [Code of Conduct](CODE_OF_CONDUCT.md), which applies to everyone here.

## Privacy

templebash has no account, no tracking and no network code of its own. Programs you run in it, including the plugin tools, use the network as usual.

## License

templebash is under the [MIT License](LICENSE). The built-in JetBrains Mono font is under the SIL Open Font License, and its text comes with every download.
