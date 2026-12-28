# case: fs-rm-recursive
mkdir -p d/e/f
touch d/e/f/x
rm -r d
test -e d || echo removed
