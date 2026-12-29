# case: grep-exit-codes
echo a | grep -q a; echo "rc=$?"
echo a | grep -q b; echo "rc=$?"
grep -q a nope 2>/dev/null; echo "rc=$?"
