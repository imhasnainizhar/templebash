# case: fs-cp-preserve-mtime
touch -d '2020-01-02 03:04:05 UTC' a
cp -p a b
stat -c %Y a b
