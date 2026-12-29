#!/usr/bin/env bash
# Collects the licence texts that go into every package.
#   licenses.sh <out-dir>     needs cargo-about 0.9.3
set -euo pipefail
cd "$(dirname "$0")/.."
out=$1
mkdir -p "$out"

cargo about generate --fail --locked -c packaging/about.toml \
    -m crates/tb-app/Cargo.toml -o "$out/THIRD-PARTY-LICENSES.txt" packaging/about.hbs

# Some licence texts come from a template with an unfilled copyright line. For a
# crate listed in crate-notices.txt that line points at the notice there. Any
# other placeholder stops the build.
notices=packaging/licenses/crate-notices.txt
awk '
    FILENAME == ARGV[1] { sub(/\r$/, ""); if ($0 ~ /^[^ ]+ [0-9][^ ]*$/) listed[$0] = 1; next }
    /^================/ { missing = ""; users = 0 }
    /^Used by:/ { users = 1; print; next }
    users && /^$/ { users = 0 }
    users && !(($1 " " $2) in listed) { missing = missing " " $1 " " $2 ";" }
    /^[ \t]*Copyright .*(<year>|\[yyyy\]|[{]yyyy[}])/ {
        if (missing == "") {
            print "Copyright: see \"Copyright notices of the crates\" below."
            next
        }
        print "licenses.sh: no copyright notice for:" missing >"/dev/stderr"
    }
    { print }
' "$notices" "$out/THIRD-PARTY-LICENSES.txt" >"$out/licences.tmp"
mv "$out/licences.tmp" "$out/THIRD-PARTY-LICENSES.txt"
cat "$notices" >>"$out/THIRD-PARTY-LICENSES.txt"

# The font licences come without the fonts' copyright notices, and Hack's own
# licence is not in the crate's licence expression, so both are added here.
fonts=$(cargo metadata --locked --format-version 1 |
    jq -r '.packages[] | select(.name == "epaint_default_fonts") | .manifest_path' | tr -d '\r')
cat packaging/licenses/egui-fonts.txt "${fonts%Cargo.toml}fonts/Hack-Regular.txt" \
    >>"$out/THIRD-PARTY-LICENSES.txt"

placeholders='<year>|<owner>|<copyright holders?>|[[{](yyyy|year|fullname|name of copyright owner)[]}]'
if grep -niE "$placeholders" "$out/THIRD-PARTY-LICENSES.txt" >&2; then
    echo 'licenses.sh: placeholder copyright lines are left in the licence file.' >&2
    echo 'Clarify the crate in packaging/about.toml or add it to crate-notices.txt.' >&2
    exit 1
fi

cmp crates/tb-render/assets/OFL.txt packaging/licenses/JetBrainsMono-OFL.txt
cp packaging/licenses/JetBrainsMono-OFL.txt "$out/"
