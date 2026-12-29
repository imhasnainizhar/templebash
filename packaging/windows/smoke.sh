#!/usr/bin/env bash
# Unpacks the Windows zip and runs what comes out.
#   smoke.sh <dist-dir> <label> <version> [expected-dir]
# With <expected-dir> the package must hold the bundled shell, without it it must not.
set -euo pipefail
name=templebash-$2-windows-x86_64
want="templebash $3"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# A path with spaces, as a user may well have.
unpack="$work/with space/Temple Bash"
mkdir -p "$unpack"
7z x -bso0 -o"$(cygpath -w "$unpack")" "$(cygpath -w "$1/$name.zip")"
test -s "$unpack/$name/licenses/THIRD-PARTY-LICENSES.txt"
# What is inside, for whoever checks the run.
(cd "$unpack" && find "$name" -path "$name/sh" -prune -o -type f -exec ls -l {} +)
exe=$unpack/$name/templebash.exe
resources=$(7z l "$(cygpath -w "$exe")")
grep -E 'rsrc.*ICON' <<<"$resources" || { echo "the exe has no icon" >&2; echo "$resources"; exit 1; }
# A clean Windows has no Visual C++ redistributable.
if grep -aqi 'vcruntime[0-9]*\.dll' "$exe"; then echo "the exe needs vcruntime" >&2; exit 1; fi

got=$(timeout 30 "$exe" --version | tr -d '\r')
[[ $got == "$want" ]] || { echo "--version said '$got', not '$want'" >&2; exit 1; }
echo "ok: templebash.exe"

if [[ -n ${4-} ]]; then
    du -sh "$unpack/$name/sh"
    ls -l "$1/$name.zip"
    "$(dirname "$0")/../shell/check.sh" "$exe" "$unpack/$name/sh" "$4"
else
    [[ ! -e $unpack/$name/sh ]] || { echo "the package holds the bundled shell" >&2; exit 1; }
fi
