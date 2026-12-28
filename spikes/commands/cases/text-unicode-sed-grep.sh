# case: text-unicode-sed-grep
echo 'café résumé' | sed 's/é/e/g'
echo 'café résumé' | grep -o 'r.sum.'
echo 'naïve' | grep -c 'ï'
