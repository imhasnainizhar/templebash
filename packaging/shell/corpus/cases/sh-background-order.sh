# case: sh-background-order
{ sleep 0.3; echo second; } &
{ echo first; } &
wait
