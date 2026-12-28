# case: sh-mapfile
mapfile -t lines < <(seq 1 3)
echo "${#lines[@]} ${lines[2]}"
readarray -t l2 <<< $'a\nb'
echo "${l2[1]}"
