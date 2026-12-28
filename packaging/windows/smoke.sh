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
# What is inside, for whoever checks the run.
(cd "$work" && find "$name" -type f -exec ls -l {} +)
exe=$work/$name/templebash.exe
resources=$(7z l "$(cygpath -w "$exe")")
grep -E 'rsrc.*ICON' <<<"$resources" || { echo "the exe has no icon" >&2; echo "$resources"; exit 1; }
# A clean Windows has no Visual C++ redistributable.
if grep -aqi 'vcruntime[0-9]*\.dll' "$exe"; then echo "the exe needs vcruntime" >&2; exit 1; fi

got=$(timeout 30 "$work/$name/templebash.exe" --version | tr -d '\r')
[[ $got == "$want" ]] || { echo "--version said '$got', not '$want'" >&2; exit 1; }
echo "ok: templebash.exe"
