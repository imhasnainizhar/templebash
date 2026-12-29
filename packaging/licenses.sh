#!/usr/bin/env bash
# Collects the licence texts that go into every package.
#   licenses.sh <out-dir>     needs cargo-about 0.9.3
set -euo pipefail
cd "$(dirname "$0")/.."
out=$1
mkdir -p "$out"

cargo about generate --fail --locked -c packaging/about.toml \
    -m crates/tb-app/Cargo.toml -o "$out/THIRD-PARTY-LICENSES.txt" packaging/about.hbs

# The font licences come without the fonts' copyright notices, and Hack's own
# licence is not in the crate's licence expression, so both are added here.
fonts=$(cargo metadata --locked --format-version 1 |
    jq -r '.packages[] | select(.name == "epaint_default_fonts") | .manifest_path' | tr -d '\r')
cat packaging/licenses/egui-fonts.txt "${fonts%Cargo.toml}fonts/Hack-Regular.txt" \
    >>"$out/THIRD-PARTY-LICENSES.txt"

cmp crates/tb-render/assets/OFL.txt packaging/licenses/JetBrainsMono-OFL.txt
cp packaging/licenses/JetBrainsMono-OFL.txt "$out/"
