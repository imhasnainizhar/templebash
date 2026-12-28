# case: sh-cd-pwd-oldpwd
mkdir sub
cd sub
basename "$PWD"
cd ..
cd - >/dev/null
basename "$PWD"
echo "$OLDPWD" | grep -c .
