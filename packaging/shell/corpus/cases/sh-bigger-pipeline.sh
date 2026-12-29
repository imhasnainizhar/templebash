# case: sh-bigger-pipeline
seq 1 20000 | sort -n | uniq | wc -l
seq 1 5000 | awk '{s+=$1} END{print s}'
