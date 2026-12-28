#!/usr/bin/env bash
# Builds templebash.exe with its icon and zips it. Runs in Git Bash on Windows.
#   package.sh <label> <licences-dir> <out-dir> [bundle-dir]
set -euo pipefail
# The bundle's folder may be relative to the caller's.
shell=${4:+$(cd "$4" && pwd)}
cd "$(dirname "$0")/../.."
label=$1 licenses=$2
mkdir -p "$3"
out=$(cd "$3" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

rc=$(ls "/c/Program Files (x86)/Windows Kits/10/bin/"10.*/x64/rc.exe | sort -V | tail -1)
"$rc" -nologo -fo "$(cygpath -w "$work/templebash.res")" "$(cygpath -w packaging/windows/templebash.rc)"

# crt-static: the exe then runs without the Visual C++ redistributable.
# The linker takes the compiled resource, so no build script is needed.
CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static" \
    cargo rustc --release --locked -p tb-app --bin templebash \
    --target x86_64-pc-windows-msvc -- -C link-arg="$(cygpath -w "$work/templebash.res")"

name=templebash-$label-windows-x86_64
stage=$work/$name
mkdir "$stage"
cp target/x86_64-pc-windows-msvc/release/templebash.exe "$stage/"
cp LICENSE "$stage/LICENSE.txt"
cp -R "$licenses" "$stage/licenses"
sed "s/@LABEL@/$label/" packaging/windows/README.txt >"$stage/README.txt"
[[ -z $shell ]] || cp -R "$shell" "$stage/sh"
(cd "$work" && 7z a -tzip -bso0 "$(cygpath -w "$out/$name.zip")" "$name")
