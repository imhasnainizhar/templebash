#!/usr/bin/env bash
# Unpacks the macOS zip and disk image, checks the signature and runs both
# architectures.
#   smoke.sh <dist-dir> <label> <version> [expected-dir]
# With <expected-dir> the app must hold the bundled shell, without it it must not.
set -euo pipefail
want="templebash $3"
work=$(mktemp -d)
mnt=$(mktemp -d)
trap 'hdiutil detach "$mnt" >/dev/null 2>&1 || true; rm -rf "$work"; rmdir "$mnt" 2>/dev/null || true' EXIT

# A path with spaces, as a user may well have.
unpack="$work/with space/Temple Bash"
mkdir -p "$unpack"
ditto -x -k "$1/templebash-$2-macos-universal.zip" "$unpack"
app=$unpack/templebash.app
# What is inside, for whoever checks the run.
find "$work" -name shell -prune -o -type f -exec ls -l {} +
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

shell=$app/Contents/Resources/shell
if [[ -n ${4-} ]]; then
    lipo "$shell/bin/bash" -verify_arch arm64 x86_64
    du -sh "$shell"
    ls -l "$1/templebash-$2-macos-universal.zip"
    "$(dirname "$0")/../shell/check.sh" "$app/Contents/MacOS/templebash" "$shell" "$4"
else
    [[ ! -e $shell ]] || { echo "the app holds the bundled shell" >&2; exit 1; }
fi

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
