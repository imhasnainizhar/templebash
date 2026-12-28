# case: awk-fields
echo 'a b c' | awk '{print $2}'
echo 'a b c' | awk '{print $NF}'
echo 'a:b:c' | awk -F: '{print $1 "-" $3}'
printf 'a 1\nb 2\n' | awk '{print NR": "$0}'
