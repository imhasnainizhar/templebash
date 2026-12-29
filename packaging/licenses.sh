#!/usr/bin/env bash
# Collects the licence texts that go into every package.
#   licenses.sh <out-dir>     needs cargo-about 0.9.3
set -euo pipefail
cd "$(dirname "$0")/.."
out=$1
mkdir -p "$out"

cargo about generate --fail --locked -c packaging/about.toml \
    -m crates/tb-app/Cargo.toml -o "$out/THIRD-PARTY-LICENSES.txt" packaging/about.hbs

cmp crates/tb-render/assets/OFL.txt packaging/licenses/JetBrainsMono-OFL.txt
cp packaging/licenses/JetBrainsMono-OFL.txt "$out/"
