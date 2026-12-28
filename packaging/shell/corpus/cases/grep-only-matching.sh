# case: grep-only-matching
echo 'a1b22c333' | grep -o '[0-9]\+'
echo 'foo=1 bar=2' | grep -oE '[a-z]+=[0-9]'
