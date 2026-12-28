# case: find-exec
touch a.c b.c c.h
find . -name '*.c' -exec echo found {} \; | sort
find . -name '*.c' -exec echo {} + | tr ' ' '\n' | sort
