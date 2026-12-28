# case: text-cut-fields
echo 'a:b:c:d' | cut -d: -f2
echo 'a:b:c:d' | cut -d: -f2-3
echo 'a:b:c:d' | cut -d: -f3-
echo 'a:b:c:d' | cut -d: --complement -f1
