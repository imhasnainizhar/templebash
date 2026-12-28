# case: fs-mkdir-parents
mkdir -p a/b/c
find a | sort
mkdir a 2>/dev/null
echo "rc=$?"
