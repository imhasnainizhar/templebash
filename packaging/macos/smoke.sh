#!/usr/bin/env bash
# Unpacks the macOS zip, checks the signature and runs both architectures.
#   smoke.sh <dist-dir> <label> <version>
set -euo pipefail
want="templebash $3"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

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
