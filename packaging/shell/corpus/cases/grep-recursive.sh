# case: grep-recursive
mkdir -p d/sub
echo needle > d/a.txt
echo hay > d/b.txt
echo needle > d/sub/c.txt
grep -r needle d | sort
grep -rl needle d | sort
grep -rh needle d
grep -r needle d --include='*.txt' -c | sort
