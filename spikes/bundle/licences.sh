#!/bin/bash
# Facts only: the licence files a bundle carries and what its programs print about themselves.
# Usage: licences.sh "LICDIR[:LICDIR...]" "program program ..."     (programs looked up on PATH)
IFS=: read -r -a DIRS <<< "$1"
echo "== licence files shipped (dir | file | first non-empty line)"
for L in "${DIRS[@]}"; do
  for d in "$L"/*/; do
    [ -d "$d" ] || continue
    echo "-- $(basename "$d")"
    for f in "$d"*; do
      [ -f "$f" ] || continue
      printf '   %s | %s | %s\n' "$(basename "$f")" "$(wc -c < "$f" | tr -d ' ') B" "$(grep -m1 -v '^[[:space:]]*$' "$f" | cut -c1-110)"
      grep -m2 -E '^[[:space:]]*(Version [0-9]|GNU (LESSER |LIBRARY )?GENERAL PUBLIC LICENSE)' "$f" | sed 's/^/        /' || true
    done
  done
done
echo
echo "== what each program prints (--version, lines mentioning licence or GPL)"
for p in $2; do
  exe="$(type -P "$p" 2>/dev/null)" || { echo "-- $p: not found"; continue; }
  echo "-- $p ($exe)"
  "$exe" --version </dev/null 2>&1 | head -n 12 | grep -i -E 'licen|GPL|copyright' | sed 's/^/   /' || true
done
echo
echo "== GPLv3 section 6 as shipped (first COPYING that has it)"
for L in "${DIRS[@]}"; do
  f="$(grep -l '6. Conveying Non-Source Forms' "$L"/*/COPYING 2>/dev/null | head -n 1)"
  [ -n "$f" ] && { echo "from $f"; awk '/^ *6\. Conveying Non-Source Forms/{p=1} /^ *7\. Additional Terms/{p=0} p' "$f"; break; }
done
