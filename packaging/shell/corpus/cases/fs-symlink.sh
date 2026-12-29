# case: fs-symlink
echo target > t
ln -s t l
readlink l
cat l
test -L l && echo is-symlink
