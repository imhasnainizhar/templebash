# case: sed-inplace
printf 'one\ntwo\n' > f
sed -i 's/one/1/' f
cat f
sed -i.bak 's/two/2/' f
cat f f.bak
