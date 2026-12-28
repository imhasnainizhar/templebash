# case: sh-exit-codes
false; echo $?
(exit 5); echo $?
! true; echo $?
true && echo and || echo or
false || echo or2
nope-cmd 2>/dev/null; echo $?
