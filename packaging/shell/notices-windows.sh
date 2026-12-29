#!/usr/bin/env bash
# Adds to the Windows bundle the licence texts that the release does not carry,
# and SOURCES.
#   notices-windows.sh <download-dir> <bundle-dir>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
dl=${1:?download folder} out=${2:?bundle folder}

for program in bash coreutils findutils sed grep gawk tar gzip diffutils less; do
    mkdir -p "$out/licenses/$program"
    cp "$dl/COPYING" "$out/licenses/$program/COPYING" # GPL 3
done
# less has a licence of its own beside the GPL.
# From stdin: GNU tar reads `D:\...` as a remote host.
tar -xz -C "$out/licenses/less" --strip-components=1 less-710/LICENSE <"$dl/less-710.tar.gz"
mkdir -p "$out/licenses/msys2-runtime" "$out/licenses/git"
cp "$dl"/{CYGWIN_LICENSE,COPYING,COPYING.LIB} "$out/licenses/msys2-runtime/"
cp "$out/LICENSE.txt" "$out/licenses/git/"

pin() { # file-name: "url", then its sha256
    awk -v name="$1" '!/^#/ { n = split($2, p, "/"); if (p[n] == name) print $2 "\n  sha256 " $1 }' "$here/pins.txt"
}
{
    echo "The licences and sources of this folder have not had a legal review (BR-shell-11)."
    echo "Do not publish it before that review."
    echo
    echo "Binaries: Git for Windows 2.56.1.windows.2, portable release"
    echo "  $(pin PortableGit-2.56.1.2-64-bit.7z.exe)"
    echo
    echo "msys-2.0.dll, the licence text as of this commit:"
    echo "  $(pin CYGWIN_LICENSE)"
    echo
    echo "Packages of this bundle with no source recorded here (needs review):"
    # grep's exit code is 1 when every package has a record.
    tr -d '\r' <"$out/etc/package-versions.txt" |
        grep -vxFf <(grep -v '^[ #]' "$here/sources-windows.txt") || true
    echo
    cat "$here/sources-windows.txt"
} >"$out/SOURCES"
