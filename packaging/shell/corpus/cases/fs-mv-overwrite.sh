# case: fs-mv-overwrite
echo 1 > a
echo 2 > b
mv -f a b
cat b
test -e a || echo gone
