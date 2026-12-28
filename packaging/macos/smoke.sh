#!/usr/bin/env bash
# Unpacks the macOS zip, checks the signature and runs both architectures.
#   smoke.sh <dist-dir> <label> <version> [expected-dir]
# With <expected-dir> the app must hold the bundled shell, without it it must not.
set -euo pipefail
want="templebash $3"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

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
