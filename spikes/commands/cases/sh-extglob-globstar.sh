# case: sh-extglob-globstar
shopt -s extglob globstar
mkdir -p d/e
touch a.c b.h d/e/x.c
echo @(a|b).*
echo !(*.h)
echo **/*.c
