#!/usr/bin/env bash
# The macOS bundle: bash with its official patches and the GNU tools, built from
# the pinned tarballs for both architectures and signed ad hoc. About an hour.
#   build-macos.sh <work-dir> <out-dir>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "${1:?work folder}"
work=$(cd "$1" && pwd) out=${2:?output folder}
export MACOSX_DEPLOYMENT_TARGET=13.0
export CFLAGS="-O2 -mmacosx-version-min=13.0" LDFLAGS="-mmacosx-version-min=13.0"
export MAKEINFO=: HELP2MAN=:
jobs=$(sysctl -n hw.ncpu)

patches=$(awk '!/^#/ { n = split($2, p, "/"); if (p[n] ~ /^bash53-[0-9]+$/) print p[n] }' "$here/pins.txt" | sort)
if [[ -z $patches ]]; then
    echo "pins.txt has no bash patches; run pin-bash-patches.sh" >&2
    exit 1
fi
# The word list is what fetch.py takes.
python3 "$here/fetch.py" $patches --pins "$here/pins.txt" --out "$work/dl"

build() { # arch name tarball configure-args...
    local arch=$1 name=$2 tarball=$3
    shift 3
    local prefix=$work/$arch src=$work/src bld=$work/build run=()
    # configure's test programs must be of the target; make cross-compiles
    # natively, which is many times faster than all of it under Rosetta.
    [[ $arch == x86_64 ]] && run=(arch -x86_64)
    echo "== $arch $name"
    python3 "$here/fetch.py" "$tarball" --pins "$here/pins.txt" --out "$work/dl"
    rm -rf "${src:?}" "${bld:?}"
    mkdir -p "$src" "$bld"
    tar -xf "$work/dl/$tarball" -C "$src" --strip-components=1
    if [[ $name == bash ]]; then
        for p in $patches; do patch -p0 -s -d "$src" <"$work/dl/$p"; done
    fi
    (
        cd "$bld"
        export CC="clang -arch $arch"
        ${run[@]+"${run[@]}"} "$src/configure" --prefix="$prefix" "$@" >log 2>&1 &&
            make -j"$jobs" >>log 2>&1 && make install >>log 2>&1 || { tail -n 60 log; exit 1; }
    )
    mkdir -p "$prefix/share/licenses/$name"
    for f in COPYING COPYING.LIB LICENSE; do
        [[ ! -f $src/$f ]] || cp "$src/$f" "$prefix/share/licenses/$name/"
    done
}

n=--disable-nls
for arch in arm64 x86_64; do
    rm -rf "${work:?}/${arch:?}"
    build $arch bash bash-5.3.tar.gz $n --without-bash-malloc --with-curses --without-installed-readline
    build $arch coreutils coreutils-9.12.tar.xz $n --disable-acl --disable-xattr --without-selinux --without-gmp \
        --without-openssl --disable-libcap --enable-no-install-program=stdbuf
    build $arch findutils findutils-4.11.0.tar.xz $n --without-selinux
    build $arch sed sed-4.10.tar.xz $n --without-selinux --disable-acl
    build $arch grep grep-3.12.tar.xz $n --disable-perl-regexp
    build $arch gawk gawk-5.4.2.tar.xz $n --without-readline --without-mpfr --disable-extensions
    build $arch tar tar-1.35.tar.xz $n --without-selinux --without-posix-acls --without-xattrs LIBS=-liconv
    build $arch gzip gzip-1.15.tar.xz
    build $arch diffutils diffutils-3.12.tar.xz $n
    build $arch less less-710.tar.gz --with-regex=posix
done

# What a terminal does not need. Licences stay.
p=$work/arm64
rm -rf "${p:?}"/share/{man,info,doc,locale,bash-completion,gawk} "${p:?}/include" "${p:?}/lib" "${p:?}/bin/bashbug"
[[ -e $p/bin/awk ]] || ln -s gawk "$p/bin/awk"
[[ -e $p/bin/sh ]] || ln -s bash "$p/bin/sh"

# Join the architectures, then sign: strip and lipo leave no valid signature.
find "$p" -type f | while read -r f; do
    file "$f" | grep -q Mach-O || continue
    other=$work/x86_64${f#"$p"}
    lipo -create -output "$f.universal" "$f" "$other"
    mv "$f.universal" "$f"
    strip -x "$f"
    codesign --force --sign - "$f"
done

{
    echo "The licences and sources of this folder have not had a legal review (BR-shell-11)."
    echo "Do not publish it before that review."
    echo
    echo "Built from these sources by packaging/shell/build-macos.sh, which holds the"
    echo "configure options. bash has the patches listed, applied in order."
    awk '!/^#/ && !/PortableGit|msys2-runtime/ { print "\n" $2 "\n  sha256 " $1 }' "$here/pins.txt"
} >"$p/SOURCES"

[[ ! -e $out ]] || { echo "$out already exists" >&2; exit 1; }
mkdir -p "$(dirname "$out")"
mv "$p" "$out"
du -sh "$out"
