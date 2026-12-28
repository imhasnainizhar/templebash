#!/bin/bash
# Throwaway proof, macOS second half: measure, scan, trim, compress, MOVE, run the corpus.
# Usage: finalize-macos.sh ARCH WORK OUT      (build-macos.sh ARCH WORK ran before)
set -euo pipefail
ARCH="$1"; WORK="$2"; OUT="$3"
HERE="$(cd "$(dirname "$0")" && pwd)"
H="$HERE/../commands/harness.py"
PREFIX="$WORK/prefix"
mkdir -p "$OUT"
log() { echo "$@" | tee -a "$OUT/summary.txt"; }
bytes() { python3 "$H" size "$1" | tail -n 1 | awk '{print $1}' | tr -d ,; }   # apparent bytes, symlinks not followed
files() { find "$1" \( -type f -o -type l \) | wc -l | tr -d ' '; }
: > "$OUT/summary.txt"

log "arch $ARCH, host $(uname -m) $(sw_vers -productVersion), clang $(clang --version | head -n 1)"
T=0; for f in "$PREFIX"/.built/*; do s=$(cat "$f"); T=$((T+s)); log "build seconds $(basename "$f") $s"; done
log "build seconds TOTAL $T"
log "BUILT bytes $(bytes "$PREFIX") files $(files "$PREFIX")"
du -k -d 2 "$PREFIX" | sort -rn | head -n 25 > "$OUT/built-dirs.txt"

# Absolute build-prefix strings baked into files (what stops the folder being moved, if anything)
grep -rlF "$PREFIX" "$PREFIX" 2>/dev/null | sed "s|^$PREFIX/||" | sort > "$OUT/prefix-strings.txt" || true
log "files containing the build prefix string: $(wc -l < "$OUT/prefix-strings.txt" | tr -d ' ')"

# Trim: what a terminal does not need. Keep licences.
rm -rf "$PREFIX/share/man" "$PREFIX/share/info" "$PREFIX/share/doc" "$PREFIX/share/locale" "$PREFIX/include" \
       "$PREFIX/lib/pkgconfig" "$PREFIX/bin/bashbug" "$PREFIX/share/bash-completion" "$PREFIX/share/gawk" "$PREFIX/lib/gawk"
find "$PREFIX/lib" -name '*.a' -delete 2>/dev/null || true
find "$PREFIX" -type d -empty -delete 2>/dev/null || true
[ -e "$PREFIX/bin/awk" ] || ln -s gawk "$PREFIX/bin/awk"
[ -e "$PREFIX/bin/sh" ] || ln -s bash "$PREFIX/bin/sh"
# strip and re-sign every Mach-O (strip invalidates the signature; arm64 needs at least an ad-hoc one)
find "$PREFIX" -type f | while read -r f; do
  if file "$f" | grep -q 'Mach-O'; then strip -x "$f" 2>/dev/null || true; codesign --force --sign - "$f" 2>/dev/null || true; fi
done
log "TRIMMED bytes $(bytes "$PREFIX") files $(files "$PREFIX")"
du -k -d 2 "$PREFIX" | sort -rn | head -n 25 > "$OUT/trimmed-dirs.txt"
( cd "$PREFIX" && ls -1 bin | wc -l | xargs echo "programs in bin:" ) | tee -a "$OUT/summary.txt"

# Dependencies: every Mach-O, every library it loads
find "$PREFIX" -type f | while read -r f; do
  file "$f" | grep -q 'Mach-O' && { echo "== ${f#$PREFIX/}"; otool -L "$f" | tail -n +2 | awk '{print $1}'; } || true
done > "$OUT/otool-all.txt"
grep -v '^==' "$OUT/otool-all.txt" | sort | uniq -c | sort -rn > "$OUT/otool-libs.txt"
log "otool -L: distinct libraries loaded across the bundle:"; cat "$OUT/otool-libs.txt" | tee -a "$OUT/summary.txt"
NONSYS="$(grep -v '^==' "$OUT/otool-all.txt" | sort -u | grep -v -E '^(/usr/lib/|/System/Library/)' || true)"
if [ -n "$NONSYS" ]; then log "NON-SYSTEM LIBRARIES: $NONSYS"; else log "all loaded libraries are under /usr/lib or /System/Library"; fi
for f in "$PREFIX"/bin/bash "$PREFIX"/bin/ls; do lipo -archs "$f" | sed "s|^|archs of $(basename "$f"): |" | tee -a "$OUT/summary.txt"; done

# Compress
( cd "$WORK" && tar -czf bundle.tar.gz -C prefix . && tar -cJf bundle.tar.xz -C prefix . )
log "COMPRESSED tar.gz $(stat -f %z "$WORK/bundle.tar.gz") tar.xz $(stat -f %z "$WORK/bundle.tar.xz")"

# Licences while the tree is whole
PATH="$PREFIX/bin:/usr/bin:/bin" bash "$HERE/licences.sh" "$PREFIX/share/licenses" "bash ls find xargs sed grep awk tar gzip diff less" > "$OUT/licences.txt" 2>&1 || true

# MOVE to a path with a space, remove everything else from the build
DST="$RUNNER_TEMP/with space/Temple Bash/bundle"
mkdir -p "$(dirname "$DST")"
mv "$PREFIX" "$DST"
[ ! -e "$PREFIX" ] || { log "original still exists"; exit 1; }
rm -rf "$WORK"
[ ! -e "$WORK" ] || { log "work dir still exists"; exit 1; }
log "moved to: $DST ; original and build tree removed"

# Corpus, only the moved bin dir on PATH
python3 "$H" run --candidate "macos-$ARCH-gnu-built-moved" --shell "$DST/bin/bash" \
  --path "$DST/bin" --allow "$DST/bin" \
  --expected "$GITHUB_WORKSPACE/expected" --cases "$GITHUB_WORKSPACE/spikes/commands/cases" --out "$OUT/results" | tee "$OUT/corpus.txt"
