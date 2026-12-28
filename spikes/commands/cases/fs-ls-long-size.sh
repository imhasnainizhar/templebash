# case: fs-ls-long-size
printf 'hello' > f
ls -l f | tr -s ' ' | cut -d' ' -f5
