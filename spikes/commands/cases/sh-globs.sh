# case: sh-globs
touch a.txt b.txt c.log ab
echo *.txt
echo ?.txt
echo [ab].txt
echo [!a]*.txt
echo nomatch*
