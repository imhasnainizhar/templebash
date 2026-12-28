# case: sh-quoting
a='x  y'
echo $a
echo "$a"
echo '$a'
echo "a\$b"
echo $'tab\there'
echo "multi
line"
