# case: fs-cp-recursive
mkdir -p d/sub
echo 1 > d/x
echo 2 > d/sub/y
cp -r d d2
find d2 | sort
