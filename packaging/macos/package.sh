#!/usr/bin/env bash
# Builds both architectures, joins them into templebash.app, signs it ad hoc,
# zips it and makes a disk image. Runs on macOS.
#   package.sh <label> <version> <licences-dir> <out-dir> [bundle-dir]
set -euo pipefail
shell=${5:+$(cd "$5" && pwd)}
cd "$(dirname "$0")/../.."
label=$1 version=$2 licenses=$3
mkdir -p "$4"
out=$(cd "$4" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

export MACOSX_DEPLOYMENT_TARGET=13.0
targets=(aarch64-apple-darwin x86_64-apple-darwin)
rustup target add "${targets[@]}"
for target in "${targets[@]}"; do
    cargo build --release --locked -p tb-app --target "$target"
done

app=$work/stage/templebash.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/templebash" \
    "target/${targets[0]}/release/templebash" "target/${targets[1]}/release/templebash"
# A bundle version holds numbers only, so a -suffix is left off.
sed "s/@VERSION@/${version%%-*}/" packaging/macos/Info.plist >"$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
cp packaging/icon/templebash.icns "$app/Contents/Resources/"
cp LICENSE "$app/Contents/Resources/"
cp -R "$licenses" "$app/Contents/Resources/licenses"
# Its programs are signed already; the app's signature then seals them.
[[ -z $shell ]] || cp -R "$shell" "$app/Contents/Resources/shell"
codesign --force --sign - "$app"

cp LICENSE "$work/stage/"
cp -R "$licenses" "$work/stage/licenses"
sed "s/@LABEL@/$label/" packaging/macos/README.txt >"$work/stage/README.txt"
# ditto, not zip: it keeps the bundle's permissions and signature intact.
ditto -c -k --sequesterRsrc "$work/stage" "$out/templebash-$label-macos-universal.zip"

# The disk image: the app beside a link to Applications, to drag it onto.
dmg=$work/dmg
mkdir "$dmg"
ditto "$app" "$dmg/templebash.app"
ln -s /Applications "$dmg/Applications"
cp "$work/stage/README.txt" "$dmg/"
hdiutil create -volname templebash -srcfolder "$dmg" -fs HFS+ -format UDZO \
    "$out/templebash-$label-macos-universal.dmg"
