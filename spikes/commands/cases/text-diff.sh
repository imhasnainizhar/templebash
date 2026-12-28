# case: text-diff
printf 'a\nb\nc\n' > x
printf 'a\nB\nc\n' > y
diff x y
echo "rc=$?"
diff x x
echo "rc=$?"
diff -u x y | tail -n +3
