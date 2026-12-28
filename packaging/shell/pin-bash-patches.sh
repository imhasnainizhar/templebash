#!/usr/bin/env bash
# Adds every official bash 5.3 patch to pins.txt, each after its signature was
# checked. Run it where ftp.gnu.org is reachable, and review the diff.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
base=https://ftp.gnu.org/gnu/bash/bash-5.3-patches
work=$(mktemp -d)
trap 'rm -rf -- "${work:?}"' EXIT
cd "$work"
curl -sSfO https://ftp.gnu.org/gnu/gnu-keyring.gpg
list=$(curl -sSf "$base/")
grep -v '/bash-5\.3-patches/' "$here/pins.txt" >pins
for n in $(grep -o 'bash53-[0-9]\{3\}"' <<<"$list" | tr -d '"' | sort -u); do
    curl -sSf -O "$base/$n" -O "$base/$n.sig"
    gpgv --keyring ./gnu-keyring.gpg "$n.sig" "$n"
    python3 -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest(), "", sys.argv[2])' \
        "$n" "$base/$n" >>pins
done
cp pins "$here/pins.txt"
