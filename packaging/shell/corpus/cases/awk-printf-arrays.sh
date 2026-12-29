# case: awk-printf-arrays
printf 'a 1\nb 2\na 3\n' | awk '{t[$1]+=$2} END{for(k in t) printf "%s=%d\n", k, t[k]}' | sort
echo 'x' | awk '{printf "%5s|%-5s|%05.1f\n", $1, $1, 3.14159}'
