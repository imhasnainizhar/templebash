# case: sh-eval-source
echo 'X=sourced' > lib.sh
. ./lib.sh
echo $X
eval 'Y=$((1+1))'; echo $Y
cmd='echo evaled'; eval "$cmd"
