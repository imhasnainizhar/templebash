Early build of templebash @LABEL@. The builds are not signed.

| System | File | To open it |
|---|---|---|
| Linux x86_64 | `templebash-@LABEL@-linux-x86_64.tar.gz` | Extract, then run `./templebash`, or `./install.sh` to add it to your menu. |
| Debian, Ubuntu | `templebash_@LABEL@_amd64.deb` | `sudo apt install ./templebash_@LABEL@_amd64.deb` |
| Windows 10 22H2 and later | `templebash-@LABEL@-windows-x86_64.zip` | Extract, run `templebash.exe`. If Windows says it protected your PC: **More info**, then **Run anyway**. |
| macOS 13 and later | `templebash-@LABEL@-macos-universal.zip` | Unzip, move `templebash.app` to Applications, open it once. Then **System Settings**, **Privacy & Security**, **Open Anyway**. |

The Linux builds need glibc @GLIBC@ or later.

`SHA256SUMS.txt` lists the checksum of each file: `sha256sum -c SHA256SUMS.txt --ignore-missing`, or on macOS `shasum -a 256 -c SHA256SUMS.txt --ignore-missing`.
