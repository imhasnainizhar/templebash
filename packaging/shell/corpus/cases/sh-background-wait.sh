# case: sh-background-wait
sleep 0.1 &
pid=$!
wait $pid
echo "rc=$?"
( sleep 0.1; exit 4 ) &
wait $!
echo "rc=$?"
