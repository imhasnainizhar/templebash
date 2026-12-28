# case: env-set-and-print
FOO=bar env | grep '^FOO='
env FOO=baz printenv FOO
export X=1
env | grep '^X='
env -u X printenv X
echo "rc=$?"
