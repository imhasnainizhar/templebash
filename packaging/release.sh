#!/usr/bin/env bash
# Puts the files in <dir> on a draft pre-release for $TAG. A rerun uploads them
# to the same draft again; a published release is never touched.
#   TAG=v0.1.0 release.sh <dir>     needs GH_TOKEN and GH_REPO
set -euo pipefail
: "${TAG:?}" "${GH_REPO:?}"
dir=$1
label=${TAG#v}

# The list includes drafts. A failed call stops here instead of creating a second one.
drafts=$(gh api --paginate "repos/$GH_REPO/releases" --jq '.[] | select(.tag_name == env.TAG) | .draft')
if [[ -n $drafts ]]; then
    if [[ $drafts != true ]]; then
        echo "expected one draft for $TAG, found: ${drafts//$'\n'/ } (draft flags)" >&2
        exit 1
    fi
    gh release upload "$TAG" "$dir"/* --clobber
else
    glibc=$(tar -xzOf "$dir/templebash-$label-linux-x86_64.tar.gz" "templebash-$label-linux-x86_64/README.txt" |
        sed -n 's/^Needs glibc \([0-9.]*\) .*/\1/p')
    [[ -n $glibc ]]
    notes=$(mktemp)
    sed -e "s/@LABEL@/$label/g" -e "s/@GLIBC@/$glibc/g" "$(dirname "$0")/release-notes.md" >"$notes"
    gh release create "$TAG" "$dir"/* --draft --prerelease --verify-tag \
        --title "templebash $label" --notes-file "$notes"
fi
