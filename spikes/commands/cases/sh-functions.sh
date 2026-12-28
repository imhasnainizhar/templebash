# case: sh-functions
f() { echo "args=$# first=$1 all=$*"; return 3; }
f a "b c" d
echo "rc=$?"
fact() { local n=$1; if ((n<=1)); then echo 1; else echo $(( n * $(fact $((n-1))) )); fi; }
fact 6
g() { local x=inner; echo $x; }
x=outer; g; echo $x
