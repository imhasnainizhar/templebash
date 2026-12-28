#!/bin/bash
# Throwaway proof: build bash + GNU tools from pinned official tarballs into one prefix, on macOS (no network at run time).
# prefix, on macOS. Usage: build-macos.sh ARCH WORK   (ARCH = arm64 | x86_64)
# Resumable: a finished package leaves WORK/prefix/.built/<name> holding its seconds.
set -euo pipefail
ARCH="$1"; WORK="$2"
HERE="$(cd "$(dirname "$0")" && pwd)"
PREFIX="$WORK/prefix"
mkdir -p "$WORK/dl" "$PREFIX/.built"

# x86_64 on an arm64 runner runs every tool, configure tests included, under Rosetta.
RUN=(); [ "$ARCH" = x86_64 ] && RUN=(arch -x86_64)
export MACOSX_DEPLOYMENT_TARGET=11.0
export CC="clang -arch $ARCH"
export CFLAGS="-O2 -mmacosx-version-min=11.0"
export LDFLAGS="-mmacosx-version-min=11.0"
export MAKEINFO=: HELP2MAN=:
JOBS="$(sysctl -n hw.ncpu)"

build() { # name tarball configure-args...
  local name="$1" tb="$2"; shift 2
  if [ -e "$PREFIX/.built/$name" ]; then echo "== $name: cached ($(cat "$PREFIX/.built/$name") s when built)"; return; fi
  echo "== $name"
  local t0 src="$WORK/src/pkg" bld="$WORK/src/build"
  t0=$(date +%s)
  python3 "$HERE/fetch.py" "$tb" --pins "$HERE/pins.txt" --out "$WORK/dl"
  rm -rf "$WORK/src" && mkdir -p "$src" "$bld"
  tar -xf "$WORK/dl/$tb" -C "$src" --strip-components=1
  ( cd "$bld"
    ${RUN[@]+"${RUN[@]}"} "$src/configure" --prefix="$PREFIX" "$@" >"$WORK/$name.configure.log" 2>&1 || { tail -n 40 "$WORK/$name.configure.log"; exit 1; }
    ${RUN[@]+"${RUN[@]}"} make -j"$JOBS" >"$WORK/$name.make.log" 2>&1 || { tail -n 40 "$WORK/$name.make.log"; exit 1; }
    ${RUN[@]+"${RUN[@]}"} make install >"$WORK/$name.install.log" 2>&1 || { tail -n 40 "$WORK/$name.install.log"; exit 1; } )
  mkdir -p "$PREFIX/share/licenses/$name"
  for f in COPYING COPYING.LIB LICENSE; do [ -f "$src/$f" ] && cp "$src/$f" "$PREFIX/share/licenses/$name/" || true; done
  echo "$tb" > "$PREFIX/share/licenses/$name/SOURCE"
  rm -rf "$WORK/src"
  echo $(( $(date +%s) - t0 )) > "$PREFIX/.built/$name"
  echo "   built in $(cat "$PREFIX/.built/$name") s"
}

NLS="--disable-nls"
build bash       bash-5.3.tar.gz       $NLS --without-bash-malloc --with-curses --without-installed-readline
build coreutils  coreutils-9.12.tar.xz $NLS --disable-acl --disable-xattr --without-selinux --without-gmp --without-openssl --disable-libcap --enable-no-install-program=stdbuf
build findutils  findutils-4.11.0.tar.xz $NLS --without-selinux
build sed        sed-4.10.tar.xz       $NLS --without-selinux --disable-acl
build grep       grep-3.12.tar.xz      $NLS --disable-perl-regexp
build gawk       gawk-5.4.2.tar.xz     $NLS --without-readline --without-mpfr --disable-extensions
build tar        tar-1.35.tar.xz       $NLS --without-selinux --without-posix-acls --without-xattrs LIBS=-liconv
build gzip       gzip-1.15.tar.xz      
build diffutils  diffutils-3.12.tar.xz $NLS
build less       less-710.tar.gz --with-regex=posix
echo "all packages present"
