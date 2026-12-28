#!/usr/bin/env bash
# Unpacks and installs both Linux packages and runs what comes out.
#   smoke.sh <dist-dir> <label> <version>
set -euo pipefail
dist=$(cd "$1" && pwd) label=$2
want="templebash $3"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
sudo=$([[ $EUID == 0 ]] || echo sudo)

check() {
    local got
    got=$(timeout 30 "$1" --version)
    [[ $got == "$want" ]] || { echo "$1 --version said '$got', not '$want'" >&2; exit 1; }
    echo "ok: $1"
}

# What is inside, for whoever checks the run.
tar -tvzf "$dist/templebash-$label-linux-x86_64.tar.gz"
dpkg-deb --info "$dist/templebash_${label}_amd64.deb"
dpkg-deb --contents "$dist/templebash_${label}_amd64.deb"

tar -C "$work" -xzf "$dist/templebash-$label-linux-x86_64.tar.gz"
pkg=$work/templebash-$label-linux-x86_64
test -s "$pkg/licenses/THIRD-PARTY-LICENSES.txt"
check "$pkg/templebash"

home="$work/a home"
mkdir "$home"
HOME=$home "$pkg/install.sh"
check "$home/.local/bin/templebash"
grep -qxF "Exec=\"$home/.local/bin/templebash\"" "$home/.local/share/applications/templebash.desktop"
HOME=$home "$pkg/install.sh" --uninstall
left=$(find "$home" -type f)
[[ -z $left ]] || { echo "uninstall left: $left" >&2; exit 1; }

$sudo apt-get install -y --no-install-recommends "$dist/templebash_${label}_amd64.deb"
check /usr/bin/templebash
$sudo apt-get remove -y templebash
test ! -e /usr/bin/templebash
