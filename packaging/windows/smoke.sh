#!/usr/bin/env bash
# Unpacks the Windows zip and runs what comes out.
#   smoke.sh <dist-dir> <label> <version>
set -euo pipefail
name=templebash-$2-windows-x86_64
want="templebash $3"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

7z x -bso0 -o"$(cygpath -w "$work")" "$(cygpath -w "$1/$name.zip")"
test -s "$work/$name/licenses/THIRD-PARTY-LICENSES.txt"
got=$(timeout 30 "$work/$name/templebash.exe" --version | tr -d '\r')
[[ $got == "$want" ]] || { echo "--version said '$got', not '$want'" >&2; exit 1; }
echo "ok: templebash.exe"
