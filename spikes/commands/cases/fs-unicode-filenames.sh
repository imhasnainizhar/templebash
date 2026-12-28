# case: fs-unicode-filenames
touch "héllo.txt" "日本語.txt"
ls
echo ok > "é.txt"
cat "é.txt"
