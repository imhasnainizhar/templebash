# case: sh-builtin-introspection
printf -v out '%03d' 7; echo $out
type -t cd
type -t ls
command -v echo
echo ${BASH_VERSINFO[0]}
