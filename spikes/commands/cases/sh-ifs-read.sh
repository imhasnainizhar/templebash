# case: sh-ifs-read
IFS=: read -r a b c <<< 'x:y:z'
echo "$a $b $c"
IFS=, read -ra arr <<< 'p,q,r'
echo "${arr[1]} ${#arr[@]}"
read -r line <<< '  spaced  '
echo "[$line]"
