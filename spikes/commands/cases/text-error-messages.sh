# case: text-error-messages
cat nope 2>&1
echo "rc=$?"
grep x nope 2>&1
echo "rc=$?"
ls nope 2>&1
echo "rc=$?"
rm nope 2>&1
echo "rc=$?"
