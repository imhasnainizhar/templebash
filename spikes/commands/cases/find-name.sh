# case: find-name
mkdir -p d/sub
touch d/a.txt d/b.log d/sub/c.txt
find d -name '*.txt' | sort
find d -iname 'A.TXT' | sort
