#!/usr/bin/env bash
# The Windows bundle: Git for Windows' portable release without what a terminal
# does not need, plus the licence texts. Runs in Git Bash.
#   build-windows.sh <download-dir> <out-dir>     needs python and 7z
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
dl=${1:?download folder} out=${2:?output folder}
python=python3
windows=
# Git Bash reports msys, or cygwin in its newer releases.
[[ $OSTYPE == msys* || $OSTYPE == cygwin* ]] && windows=1 python=python
release=PortableGit-2.56.1.2-64-bit.7z.exe
"$python" "$here/fetch.py" "$release" CYGWIN_LICENSE COPYING COPYING.LIB less-710.tar.gz \
    --pins "$here/pins.txt" --out "$dl"
[[ ! -e $out ]] || { echo "$out already exists" >&2; exit 1; }
mkdir -p "$out"
# The self-extracting stub's own -o switch extracts nothing on a runner.
7z x -y -bd -bso0 -o"$out" "$dl/$release"
if [[ -n $windows ]]; then
    # Its exit code is 1 also when every script ran.
    (cd "$out" && cmd //c post-install.bat </dev/null) || true
    [[ ! -d $out/etc/post-install ]] || { echo "post-install did not finish" >&2; exit 1; }
fi

# Launchers, editors, documentation, Tcl/Tk, Perl and what is written in it,
# gpg, git-lfs, Git Credential Manager and the git network daemons.
core=ucrt64/libexec/git-core
trim=(
    git-bash.exe git-cmd.exe post-install.bat ReleaseNotes.html README.portable
    usr/bin/{mintty,vim,vimdiff,vi,view,ex,rvim,rview,xxd}.exe usr/share/{mintty,vim,doc,man,info,locale,bash-completion}
    ucrt64/share/{doc,man,info,locale,git-gui,gitk,gitweb,perl5} ucrt64/lib/perl5
    ucrt64/bin/{gitk,git-gui.exe} "$core"/{git-gui,git-gui--askpass,git-citool}
    'ucrt64/lib/tcl8*' 'ucrt64/lib/tk8*' 'ucrt64/lib/tcl*.dll' 'ucrt64/bin/wish*.exe' 'ucrt64/bin/tcl*.dll' 'ucrt64/bin/tk*.dll'
    'usr/bin/*perl*' usr/lib/perl5 usr/share/perl5
    "$core"/git-{add--interactive,archimport,cvsexportcommit,cvsimport,cvsserver,send-email,svn,instaweb}
    'usr/bin/gpg*.exe' 'usr/bin/dirmngr*.exe' usr/bin/{keyboxd,kbxutil,watchgnupg}.exe ucrt64/bin/git-lfs.exe
    'ucrt64/bin/git-credential-manager*' "$core/git-credential-manager*" mingw64
    {ucrt64/bin,"$core"}/{libSkiaSharp,libHarfBuzzSharp,av_libglesv2,msalruntime}.dll
    "$core"/git-{daemon,http-backend,http-push,imap-send,remote-ftp,remote-ftps}.exe
    ucrt64/bin/scalar.exe "$core/scalar.exe" "$core/tcl*.dll" "$core/tk*.dll"
    'usr/share/licenses/mintty' 'usr/share/licenses/vim' 'usr/share/licenses/perl-*'
)
for pattern in "${trim[@]}"; do
    # Unquoted: the patterns expand here, always inside the bundle.
    (cd "$out" && rm -rf -- ./$pattern)
done
# Both programs were just removed: git would fail to ask for a password or to
# check out a repository that uses LFS.
git config -f "$out/etc/gitconfig" --unset-all credential.helper
git config -f "$out/etc/gitconfig" --remove-section filter.lfs

"$here/notices-windows.sh" "$dl" "$out"
du -sh "$out"
