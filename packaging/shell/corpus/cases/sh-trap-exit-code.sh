# case: sh-trap-exit-code
trap 'echo "exit trap rc=$?"' EXIT
exit 7
