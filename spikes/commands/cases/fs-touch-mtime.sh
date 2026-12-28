# case: fs-touch-mtime
touch -d '2020-02-29 12:34:56 UTC' f
stat -c %Y f
date -u -r f +%Y-%m-%dT%H:%M:%S
