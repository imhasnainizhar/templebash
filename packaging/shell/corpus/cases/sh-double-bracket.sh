# case: sh-double-bracket
[[ abc == a* ]] && echo glob
[[ abc == "a*" ]] || echo literal
[[ -n x && -z "" ]] && echo and
[[ 5 -gt 3 ]] && echo gt
[[ a < b ]] && echo lt
[[ foo123 =~ ^foo([0-9]+)$ ]] && echo "m=${BASH_REMATCH[1]}"
