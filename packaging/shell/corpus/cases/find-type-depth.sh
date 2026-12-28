# case: find-type-depth
mkdir -p d/sub/deep
touch d/f d/sub/g d/sub/deep/h
find d -type f | sort
find d -type d | sort
find d -maxdepth 1 | sort
find d -mindepth 2 -type f | sort
