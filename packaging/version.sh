#!/usr/bin/env bash
# Prints version= (from Cargo.toml) and label= (used in file names).
# With TAG set, as for a release, the tag must be v<version> or
# v<version>-<suffix>.
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(cargo metadata --no-deps --format-version 1 |
    jq -r '.packages[] | select(.name == "tb-app") | .version' | tr -d '\r')
label=$version
if [[ -n ${TAG:-} ]]; then
    label=${TAG#v}
    suffix=${label#"$version"}
    if [[ $TAG != v* || $label != "$version"* || ! $suffix =~ ^(-[0-9A-Za-z.-]+)?$ ]]; then
        echo "tag '$TAG' does not match the version in Cargo.toml, $version" >&2
        exit 1
    fi
fi
printf 'version=%s\nlabel=%s\n' "$version" "$label"
