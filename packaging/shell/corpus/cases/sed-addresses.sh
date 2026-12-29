# case: sed-addresses
seq 1 6 | sed -n '2,4p'
seq 1 6 | sed '2,4d'
seq 1 6 | sed -n '$p'
seq 1 6 | sed '$d'
seq 1 6 | sed -n '2{p;q}'
seq 1 6 | sed -n '/3/,/5/p'
seq 1 6 | sed '0~2d'
