# case: sh-exit-126-127
echo 'echo hi' > noexec
./noexec 2>/dev/null; echo $?
nope-cmd 2>/dev/null; echo $?
