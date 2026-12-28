# case: sed-commands
printf 'a\nb\n' | sed 'i\
top'
printf 'a\nb\n' | sed '1a\
after'
printf 'a\nb\n' | sed 'y/ab/AB/'
printf 'a\nb\n' | sed -n '$='
printf 'a\nb\n' | sed 'N;s/\n/+/'
