# case: sed-substitute
echo 'hello world' | sed 's/o/0/'
echo 'hello world' | sed 's/o/0/g'
echo 'hello world' | sed 's/l/L/2'
echo 'hello world' | sed 's/world/[&]/'
echo 'a/b' | sed 's|/|-|'
