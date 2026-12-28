# case: fs-hardlink
echo x > a
ln a b
stat -c %h a
