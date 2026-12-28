# case: sh-command-subst
echo "$(echo a)-$(echo $(echo nested))"
echo `echo backtick`
x=$(printf 'a\nb\n')
echo "$x"
echo "[$(printf 'trail\n\n\n')]"
