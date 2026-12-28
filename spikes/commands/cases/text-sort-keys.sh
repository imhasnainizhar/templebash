# case: text-sort-keys
printf 'b 2\na 10\nc 1\n' | sort -k2n
printf 'x:3\ny:1\nz:2\n' | sort -t: -k2,2n
printf 'b 1\na 1\nc 0\n' | sort -k2,2n -s
