# case: sh-trap-err
trap 'echo "err at line $LINENO"' ERR
false
echo continues
