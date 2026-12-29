# case: sh-pipe-while-read
seq 1 3 | while read -r n; do echo "n=$n"; done
printf 'a b\nc d\n' | while read -r x y; do echo "$y-$x"; done
