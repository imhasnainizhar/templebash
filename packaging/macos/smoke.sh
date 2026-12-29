#!/usr/bin/env bash
# Unpacks the macOS zip and disk image, checks the signature and runs both
# architectures.
#   smoke.sh <dist-dir> <label> <version>
set -euo pipefail
want="templebash $3"
work=$(mktemp -d)
mnt=$(mktemp -d)
trap 'hdiutil detach "$mnt" >/dev/null 2>&1 || true; rm -rf "$work"; rmdir "$mnt" 2>/dev/null || true' EXIT

ditto -x -k "$1/templebash-$2-macos-universal.zip" "$work"
app=$work/templebash.app
# What is inside, for whoever checks the run.
find "$work" -type f -exec ls -l {} +
plutil -p "$app/Contents/Info.plist"
codesign --verify --deep --strict --verbose=2 "$app"
lipo "$app/Contents/MacOS/templebash" -verify_arch arm64 x86_64
test -s "$app/Contents/Resources/licenses/THIRD-PARTY-LICENSES.txt"
# x86_64 runs under Rosetta on an arm runner.
for arch in arm64 x86_64; do
    got=$(arch "-$arch" "$app/Contents/MacOS/templebash" --version)
    [[ $got == "$want" ]] || { echo "$arch --version said '$got', not '$want'" >&2; exit 1; }
    echo "ok: $arch"
done

# As a user does it: open the image, drag the app out, run it.
dmg=$1/templebash-$2-macos-universal.dmg
ls -l "$dmg"
hdiutil attach -nobrowse -readonly -mountpoint "$mnt" "$dmg"
[[ $(readlink "$mnt/Applications") == /Applications ]]
ditto "$mnt/templebash.app" "$work/Applications/templebash.app"
codesign --verify --deep --strict "$work/Applications/templebash.app"
got=$("$work/Applications/templebash.app/Contents/MacOS/templebash" --version)
[[ $got == "$want" ]] || { echo "the copied app said '$got', not '$want'" >&2; exit 1; }
hdiutil detach "$mnt"
echo "ok: disk image"
