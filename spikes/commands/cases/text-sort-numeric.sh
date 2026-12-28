# case: text-sort-numeric
printf '10\n9\n100\n1\n' | sort
printf '10\n9\n100\n1\n' | sort -n
printf '10\n9\n100\n1\n' | sort -rn
printf '1K\n1M\n1G\n512\n' | sort -h
