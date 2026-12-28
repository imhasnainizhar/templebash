# case: grep-words-fixed-line
printf 'cat\ncatalog\na.c\nabc\n' > f
grep -w cat f
grep -F 'a.c' f
grep -x cat f
grep -e cat -e abc f
