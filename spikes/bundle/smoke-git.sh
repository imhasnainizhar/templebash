#!/bin/bash
# Run by the bundled bash with only the bundle on PATH: is git usable from where it was moved to?
set -u
W="$HOME/smoke-$$"; mkdir -p "$W" && cd "$W" || exit 1
echo "git: $(type -P git)"; git --version
echo "exec-path: $(git --exec-path)"
git init -q repo && cd repo || exit 1
echo hi > a.txt && git add a.txt || echo "FAIL add"
git -c user.name=t -c user.email=t@example.invalid commit -q -m first || echo "FAIL commit"
git log --oneline | sed 's/^[0-9a-f]* /log: /'
git status -sb | head -n 1
echo more >> a.txt && git diff --stat | tail -n 1
git clone -q . ../clone && echo "clone: ok ($(ls ../clone | tr '\n' ' '))" || echo "FAIL clone"
git -c user.name=t -c user.email=t@example.invalid stash -q && echo "stash: ok"
# network at build time only (certificate lookup relative to the moved folder); not a run-time need
git ls-remote --heads https://github.com/imhasnainizhar/templebash 2>&1 | head -n 1 | cut -c1-60 | sed 's/^/ls-remote https: /' || true
git ls-remote --exit-code https://github.com/imhasnainizhar/templebash >/dev/null 2>&1; echo "ls-remote https exit: $?"
