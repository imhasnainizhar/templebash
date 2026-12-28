# case: text-uniq
printf 'a\na\nb\nc\nc\nc\n' | uniq
printf 'a\na\nb\nc\nc\nc\n' | uniq -c | tr -s ' '
printf 'a\na\nb\nc\nc\nc\n' | uniq -d
printf 'a\na\nb\nc\nc\nc\n' | uniq -u
printf 'A\na\n' | uniq -i
