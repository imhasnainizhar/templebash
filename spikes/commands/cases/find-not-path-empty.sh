# case: find-not-path-empty
mkdir -p d/skip d/keep
touch d/skip/a d/keep/b
: > d/empty
echo x > d/full
find d -type f -not -path '*/skip/*' | sort
find d -type f -empty | sort
find d -type f -size -1c | sort
