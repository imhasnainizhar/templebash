# case: text-tr-delete-squeeze
echo 'a1b22c333' | tr -d '0-9'
echo 'aaabbbccc' | tr -s 'a-c'
echo 'a1b2c3' | tr -cd '0-9'
echo 'hello' | tr 'el' 'ip'
printf 'a b\tc\n' | tr -s '[:space:]' '_'
