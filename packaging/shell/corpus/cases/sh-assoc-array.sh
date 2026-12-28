# case: sh-assoc-array
declare -A m
m[k1]=v1; m[k2]=v2
for k in "${!m[@]}"; do echo "$k=${m[$k]}"; done | sort
echo "${#m[@]} ${m[k1]}"
unset 'm[k1]'; echo "${#m[@]}"
