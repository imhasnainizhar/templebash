# case: sh-case
for v in apple kiwi x; do
  case $v in
    a*) echo "A:$v";;
    k*|j*) echo "K:$v";;
    *) echo "other:$v";;
  esac
done
