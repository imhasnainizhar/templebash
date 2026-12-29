#!/usr/bin/env bash
# Builds templebash.exe with its icon, zips it and makes the setup program.
# Runs in Git Bash on Windows, with Inno Setup 6.
#   package.sh <label> <version> <licences-dir> <out-dir> [bundle-dir]
set -euo pipefail
# The bundle's folder may be relative to the caller's.
shell=${5:+$(cd "$5" && pwd)}
cd "$(dirname "$0")/../.."
label=$1 version=$2 licenses=$3
mkdir -p "$4"
out=$(cd "$4" && pwd)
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

# Without MSYS_NO_PATHCONV, Git Bash rewrites the /D and /O switches as paths.
MSYS_NO_PATHCONV=1 "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" /Qp \
    "/DLabel=$label" "/DVersion=${version%%-*}" "/DStage=$(cygpath -w "$stage")" \
    "/O$(cygpath -w "$out")" "$(cygpath -w packaging/windows/templebash.iss)"
