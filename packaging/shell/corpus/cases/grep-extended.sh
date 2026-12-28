# case: grep-extended
printf 'cat\ncot\ncut\ncart\n' > f
grep -E 'c(a|o)t' f
grep -E '^c.t$' f
grep -E 'ca?r?t' f
