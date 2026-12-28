# case: fs-rmdir-nonempty
mkdir d
touch d/f
rmdir d 2>/dev/null
echo "rc=$?"
rm d/f
rmdir d
echo "rc=$?"
