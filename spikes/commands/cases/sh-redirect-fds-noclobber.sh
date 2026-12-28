# case: sh-redirect-fds-noclobber
exec 3> f3
echo to3 >&3
exec 3>&-
cat f3
set -C
echo a > nc
echo b > nc 2>/dev/null; echo "rc=$?"
echo c >| nc
cat nc
