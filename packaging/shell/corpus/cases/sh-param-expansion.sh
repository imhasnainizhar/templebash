# case: sh-param-expansion
v=hello
echo "${v:-d} ${u:-d} ${v:+set} ${u:+set}|"
echo "${#v} ${v:1:3} ${v^^} ${v^} ${v/l/L} ${v//l/L}"
p=/a/b/c.tar.gz
echo "${p##*/} ${p%/*} ${p%.gz} ${p%%.*} ${p#/a}"
: "${w:=assigned}"; echo $w
