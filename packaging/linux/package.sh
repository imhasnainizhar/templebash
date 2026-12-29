#!/usr/bin/env bash
# Packs target/release/templebash into a tar.gz and a .deb.
#   package.sh <label> <licences-dir> <out-dir>
set -euo pipefail
cd "$(dirname "$0")/../.."
label=$1 licenses=$2
mkdir -p "$3"
out=$(cd "$3" && pwd)
bin=target/release/templebash
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The newest glibc symbol the binary asks for is the oldest glibc it runs on.
glibc=$(objdump -T "$bin" | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -1)
[[ -n $glibc ]]
echo "needs glibc $glibc or later"

name=templebash-$label-linux-x86_64
stage=$work/$name
install -Dm755 "$bin" "$stage/templebash"
install -m755 packaging/linux/install.sh "$stage/"
cp LICENSE packaging/linux/templebash.desktop packaging/icon/templebash.png \
    packaging/icon/templebash.svg "$stage/"
cp -R "$licenses" "$stage/licenses"
sed -e "s/@LABEL@/$label/" -e "s/@GLIBC@/$glibc/" packaging/linux/README.txt >"$stage/README.txt"
tar -C "$work" --owner=0 --group=0 -czf "$out/$name.tar.gz" "$name"

deb=$work/deb
doc=$deb/usr/share/doc/templebash
install -Dm755 "$bin" "$deb/usr/bin/templebash"
install -Dm644 packaging/linux/templebash.desktop "$deb/usr/share/applications/templebash.desktop"
install -Dm644 packaging/icon/templebash.png "$deb/usr/share/icons/hicolor/256x256/apps/templebash.png"
install -Dm644 packaging/icon/templebash.svg "$deb/usr/share/icons/hicolor/scalable/apps/templebash.svg"
install -Dm644 LICENSE "$doc/copyright"
cp -R "$licenses" "$doc/licenses"
mkdir -p "$deb/DEBIAN"
# ~ sorts a pre-release before the final version. The libraries under
# Recommends are loaded at run time, so the binary does not link to them.
cat >"$deb/DEBIAN/control" <<CONTROL
Package: templebash
Version: ${label//-/\~}
Architecture: amd64
Maintainer: templebash contributors
Depends: libc6 (>= $glibc), libgcc-s1
Recommends: libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libwayland-egl1, libegl1, libgl1, libvulkan1
Section: x11
Priority: optional
Homepage: https://github.com/imhasnainizhar/templebash
Description: terminal with real Linux commands
CONTROL
dpkg-deb --root-owner-group --build "$deb" "$out/templebash_${label}_amd64.deb"
