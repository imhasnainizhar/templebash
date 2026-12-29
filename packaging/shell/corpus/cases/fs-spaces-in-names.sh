# case: fs-spaces-in-names
mkdir "a b"
echo hi > "a b/c d.txt"
ls "a b"
cp "a b/c d.txt" "e f.txt"
cat "e f.txt"
