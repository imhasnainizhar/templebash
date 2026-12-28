# case: grep-context
seq 1 9 | grep -A1 5
seq 1 9 | grep -B1 5
seq 1 9 | grep -C1 5
