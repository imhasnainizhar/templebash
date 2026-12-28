# case: sh-process-subst
cat <(echo from-procsub)
diff <(echo a) <(echo a) && echo same
