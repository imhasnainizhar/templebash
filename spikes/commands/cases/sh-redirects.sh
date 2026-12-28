# case: sh-redirects
echo one > f
echo two >> f
cat f
echo err >&2 2>/dev/null
{ echo out; echo err >&2; } > o 2> e
cat o e
{ echo out; echo err >&2; } > both 2>&1
cat both
{ echo out; echo err >&2; } &> both2
cat both2
cat < f
