# case: fs-spaces-for-glob
touch "x 1.txt" "x 2.txt"
for f in x*.txt; do echo "[$f]"; done
