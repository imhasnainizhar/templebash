# case: fs-rm-force-missing
rm -f nope
echo "rc=$?"
rm nope 2>/dev/null
echo "rc=$?"
