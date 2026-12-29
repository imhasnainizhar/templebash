#!/usr/bin/env bash
# Collects the licence texts that go into every package.
#   licenses.sh <out-dir>     needs cargo-about 0.9.3
set -euo pipefail
cd "$(dirname "$0")/.."
out=$1
mkdir -p "$out"

cargo about generate --fail --locked -c packaging/about.toml \
    -m crates/tb-app/Cargo.toml -o "$out/THIRD-PARTY-LICENSES.txt" packaging/about.hbs

# The bundled font. When the renderer's copy of the licence is in the tree, the
# two must not drift apart.
renderer=crates/tb-render/assets/OFL.txt
if [[ -e $renderer ]]; then
    cmp "$renderer" packaging/licenses/JetBrainsMono-OFL.txt
fi
cp packaging/licenses/JetBrainsMono-OFL.txt "$out/"
