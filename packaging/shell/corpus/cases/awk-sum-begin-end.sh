# case: awk-sum-begin-end
printf '1\n2\n3\n' | awk '{s+=$1} END {print s}'
printf '1\n2\n3\n' | awk 'BEGIN{print "start"} {n++} END{print n, "lines"}'
printf '3\n9\n4\n' | awk 'max<$1{max=$1} END{print max}'
