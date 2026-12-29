# case: fs-chmod-octal
touch f
chmod 640 f
stat -c %a f
chmod 755 f
stat -c %a f
