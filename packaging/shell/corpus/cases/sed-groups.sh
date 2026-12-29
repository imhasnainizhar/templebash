# case: sed-groups
echo 'john smith' | sed -E 's/(\w+) (\w+)/\2, \1/'
echo 'abc' | sed 's/\(a\)\(b\)/\2\1/'
echo '2020-01-02' | sed -E 's/([0-9]+)-([0-9]+)-([0-9]+)/\3.\2.\1/'
