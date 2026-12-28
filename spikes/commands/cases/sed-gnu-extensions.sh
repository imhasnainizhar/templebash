# case: sed-gnu-extensions
echo 'hello world' | sed 's/\(.*\)/\U\1/'
echo 'Hello' | sed 's/.*/\L&/'
echo 'a b' | sed 's/ /\n/'
echo 'a.b' | sed 's/\./\t/' | od -c | head -n1
echo 'x' | sed -e 's/x/y/' -e 's/y/z/'
echo 'x' | sed --expression='s/x/q/'
