# case: text-unicode-roundtrip
s='héllo wörld ✓ 日本語 😀'
echo "$s"
echo "${#s}"
printf '%s\n' "$s" | cat
printf '\xe2\x9c\x93\n'
