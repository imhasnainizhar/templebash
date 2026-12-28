# case: grep-perl
echo 'price: 42 USD' | grep -oP '\d+(?= USD)'
