#!/usr/bin/env bash
# The bundle of an unpacked package: the command test on its bash and tools, and
# a view that runs them as the app does.
#   check.sh <templebash-program> <bundle-dir> <expected-dir>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
exe=$1 sh=$2 expected=$(cd "$3" && pwd)
test -s "$sh/SOURCES"
results=$(mktemp -d)
# Git Bash reports msys, or cygwin in its newer releases.
if [[ $OSTYPE == msys* || $OSTYPE == cygwin* ]]; then
    export PYTHONUTF8=1
    python=python
    exe=$(cygpath -w "$exe") expected=$(cygpath -w "$expected")
    # As the app sets it where the account may make links; a runner's may.
    export MSYS=winsymlinks:nativestrict
    bash=$(cygpath -w "$sh/usr/bin/bash.exe")
    # Long names, as the harness asks the bundle's cygpath for. Only these two
    # folders are allowed: Git Bash would turn `/usr/bin` here into its own.
    bin=$(cygpath -w -l "$sh/usr/bin") git=$(cygpath -w -l "$sh/ucrt64/bin")
    tools=(--path "$bin" --path "$git" --allow "$bin" --allow "$git")
    # The score and the six differences of the proof (rules/shell.md, "Known differences").
    known=fs-chmod-octal,fs-chmod-symbolic,fs-symlink,sh-exit-126-127,env-clean,text-unicode-roundtrip
    min=104
else
    python=python3
    bash=$sh/bin/bash
    tools=(--path "$sh/bin" --allow "$sh/bin")
    # No `grep -P`, and a newer `cut` than the reference.
    known=grep-perl,text-cut-chars
    min=108
fi
"$python" "$here/corpus/harness.py" run --candidate packaged --shell "$bash" "${tools[@]}" \
    --expected "$expected" --cases "$here/corpus/cases" --out "$results" --known "$known" --min-pass "$min"
cd "$here/../.."
TB_PACKAGED_EXE=$exe cargo test --locked -p tb-term --lib the_packaged -- --ignored --nocapture
