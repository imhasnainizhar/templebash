# Install, check and remove

Download a file from the [releases page](https://github.com/imhasnainizhar/templebash/releases). Pre-releases are marked as such.

| System | File |
|---|---|
| Linux x86_64 | `templebash-1.1.0-linux-x86_64.tar.gz` |
| Debian and Ubuntu x86_64 | `templebash_1.1.0_amd64.deb` |
| Linux x86_64, without installing | `templebash-1.1.0-x86_64.AppImage` |
| Windows 10 22H2 or later, x86_64 | `templebash-1.1.0-windows-x86_64-setup.exe` |
| Windows, without installing | `templebash-1.1.0-windows-x86_64.zip` |
| macOS 13 or later, Apple silicon and Intel | `templebash-1.1.0-macos-universal.dmg` |
| macOS, plain zip | `templebash-1.1.0-macos-universal.zip` |

**The files are not signed by a paid certificate.** Windows and macOS cannot tell who made them, and warn you the first time. [Check your download](#check-your-download) first.

## Linux

You need X11 or Wayland. The release notes name the oldest glibc version the files run on.

With the `.tar.gz`, these commands install templebash for your user only, under `~/.local`, and add it to your app menu:

```sh
tar -xzf templebash-1.1.0-linux-x86_64.tar.gz
cd templebash-1.1.0-linux-x86_64
./install.sh
```

To try it without installing, run `./templebash` in that folder. To remove an installed copy, run `./install.sh --uninstall`.

With the `.deb`:

```sh
sudo apt install ./templebash_1.1.0_amd64.deb
```

The AppImage is one file that runs without installing:

```sh
chmod +x templebash-1.1.0-x86_64.AppImage
./templebash-1.1.0-x86_64.AppImage
```

It uses FUSE, through the `fusermount` or `fusermount3` command. If it reports that it cannot mount, install your system's FUSE package, or add `--appimage-extract-and-run` to the second command. To remove it, delete the file.

The licence notices of the runtime in the AppImage are inside it, at `usr/share/doc/templebash/licenses/appimage-runtime.txt`.

## Windows

1. For Linux commands, install [Git for Windows](https://git-scm.com/download/win) first.
2. Run `templebash-1.1.0-windows-x86_64-setup.exe`.
3. When Windows says **Windows protected your PC**, choose **More info**, then **Run anyway**.
4. Open templebash from the Start menu.

The setup program installs for your user only and needs no administrator. It can also add templebash to your PATH. To remove it, open **Settings**, **Apps**, **Installed apps**.

To run it without installing, extract the whole `.zip` and double-click `templebash.exe`. Windows shows the same warning.

## macOS

1. Open the `.dmg` and drag `templebash.app` onto **Applications**. With the `.zip`, unzip it and move the app there.
2. Open templebash once. macOS blocks it. Close the warning.
3. Open **System Settings**, then **Privacy & Security**. Scroll to **Security** and click **Open Anyway**. The button stays for about an hour after step 2.
4. Confirm with your password.

To remove it, move the app to the Trash.

## Check your download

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
Get-FileHash .\templebash-1.1.0-windows-x86_64-setup.exe -Algorithm SHA256
```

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

[CHANGELOG.md](../CHANGELOG.md) lists what each version added.
