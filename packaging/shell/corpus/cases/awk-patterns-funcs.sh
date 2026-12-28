# case: awk-patterns-funcs
printf 'foo\nbar\nbaz\n' | awk '/ba/'
printf 'foo\nbar\nbaz\n' | awk 'NR==2'
echo 'hello world' | awk '{print length($0), toupper($1), substr($2,2,3)}'
echo 'a-b-c' | awk '{gsub(/-/,"+"); print}'
echo 'abc' | awk '{print index($0,"c")}'
