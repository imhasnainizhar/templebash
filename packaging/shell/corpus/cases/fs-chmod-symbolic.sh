# case: fs-chmod-symbolic
touch f
chmod 600 f
chmod u+x,g+r f
stat -c %a f
test -x f && echo executable
