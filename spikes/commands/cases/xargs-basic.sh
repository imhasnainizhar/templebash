# case: xargs-basic
echo 'a b c' | xargs -n1
echo 'a b c' | xargs -n2
printf '1\n2\n3\n' | xargs echo sum:
printf 'x\ny\n' | xargs -I{} echo "<{}>"
