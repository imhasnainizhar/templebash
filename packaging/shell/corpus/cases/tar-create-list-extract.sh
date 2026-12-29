# case: tar-create-list-extract
mkdir -p src/sub
echo a > src/a
echo b > src/sub/b
tar -cf out.tar src
tar -tf out.tar | sort
mkdir dst
tar -xf out.tar -C dst
cat dst/src/sub/b
