# case: sh-loops
for i in 1 2 3; do echo "i=$i"; done
for ((i=0;i<3;i++)); do echo "c=$i"; done
n=0; while ((n<3)); do echo "w=$n"; ((n++)); done
n=3; until ((n==0)); do echo "u=$n"; ((n--)); done
for i in 1 2 3 4; do [ $i = 2 ] && continue; [ $i = 4 ] && break; echo "k=$i"; done
