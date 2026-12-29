# case: tar-gzip
mkdir src
echo a > src/a
tar -czf out.tgz src
mkdir dst
tar -xzf out.tgz -C dst
cat dst/src/a
