#!/usr/bin/env bash
# Installs into home folders whose names need escaping in a desktop entry, then
# opens each entry as a desktop does. A stand-in takes the program's place.
#   install-test.sh     needs gio
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

pkg=$work/pkg
mkdir -p "$pkg/licenses"
cp linux/install.sh linux/templebash.desktop icon/templebash.png \
    icon/templebash.svg ../LICENSE "$pkg/"
# shellcheck disable=SC2016 # $0 belongs to the stand-in
printf '#!/bin/sh\n: >"$0.ran"\n' >"$pkg/templebash"
chmod +x "$pkg/templebash"

n=0 failed=0
# shellcheck disable=SC2016 # the names are meant literally
for name in 'a home' "it's \"quoted\"" 'cost $HOME `id`' 'back\slash\n' '100% %f' 'a=b 50%'; do
    n=$((n + 1))
    home="$work/$n $name"
    mkdir "$home"
    HOME=$home "$pkg/install.sh" >/dev/null
    ran=$home/.local/bin/templebash.ran
    if gio launch "$home/.local/share/applications/templebash.desktop"; then
        # gio does not wait for the program.
        for _ in {1..100}; do
            [[ -e $ran ]] && break
            sleep 0.1
        done
    fi
    if [[ -e $ran ]]; then
        echo "ok: $name"
    else
        echo "not started: $name" >&2
        failed=1
    fi
done
exit "$failed"
