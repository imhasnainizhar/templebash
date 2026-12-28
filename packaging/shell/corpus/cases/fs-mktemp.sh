# case: fs-mktemp
f=$(mktemp)
test -f "$f" && echo created
rm "$f"
test -e "$f" || echo removed
