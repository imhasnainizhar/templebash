# case: sh-arrays
a=(one two "three four")
echo "${#a[@]} ${a[1]} ${a[@]:1:1}"
a+=(five)
for e in "${a[@]}"; do echo "[$e]"; done
unset 'a[0]'
echo "${!a[@]}"
b=(x y z); echo "${b[@]:1}"
