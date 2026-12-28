# case: find-print0-xargs
touch 'a b' c
find . -type f -print0 | xargs -0 -n1 echo | sort
