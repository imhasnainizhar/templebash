# Remove from an extracted PortableGit what a terminal does not need. Prints bytes removed per item.
# Usage: trim-windows.ps1 -Root DIR [-Extras]   (-Extras: also drop Git Credential Manager and the git network daemons)
param([Parameter(Mandatory)][string]$Root, [switch]$Extras)
$items = @(
  # launchers and docs of the Git for Windows distribution itself
  'git-bash.exe', 'git-cmd.exe', 'post-install.bat', 'ReleaseNotes.html', 'README.portable',
  # terminal emulator and editors: the app brings its own terminal
  'usr\bin\mintty.exe', 'usr\share\mintty', 'usr\bin\vim.exe', 'usr\bin\vimdiff.exe', 'usr\bin\vi.exe', 'usr\bin\view.exe', 'usr\bin\ex.exe',
  'usr\bin\rvim.exe', 'usr\bin\rview.exe', 'usr\bin\xxd.exe', 'usr\share\vim',
  # documentation, man pages, translations
  'usr\share\doc', 'usr\share\man', 'usr\share\info', 'usr\share\locale', 'usr\share\bash-completion',
  'ucrt64\share\doc', 'ucrt64\share\man', 'ucrt64\share\info', 'ucrt64\share\locale',
  # Tcl/Tk programs (git gui, gitk)
  'ucrt64\share\git-gui', 'ucrt64\share\gitk', 'ucrt64\share\gitweb', 'ucrt64\bin\gitk', 'ucrt64\bin\git-gui.exe',
  'ucrt64\libexec\git-core\git-gui', 'ucrt64\libexec\git-core\git-gui--askpass', 'ucrt64\libexec\git-core\git-citool',
  'ucrt64\lib\tcl8*', 'ucrt64\lib\tk8*', 'ucrt64\lib\tcl*.dll', 'ucrt64\bin\wish*.exe', 'ucrt64\bin\tcl*.dll', 'ucrt64\bin\tk*.dll',
  # Perl and the git commands written in Perl
  'usr\bin\perl*.exe', 'usr\bin\*perl*', 'usr\lib\perl5', 'usr\share\perl5', 'ucrt64\lib\perl5', 'ucrt64\share\perl5',
  'ucrt64\libexec\git-core\git-add--interactive', 'ucrt64\libexec\git-core\git-archimport', 'ucrt64\libexec\git-core\git-cvsexportcommit',
  'ucrt64\libexec\git-core\git-cvsimport', 'ucrt64\libexec\git-core\git-cvsserver', 'ucrt64\libexec\git-core\git-send-email',
  'ucrt64\libexec\git-core\git-svn', 'ucrt64\libexec\git-core\git-instaweb',
  # gpg (commit signing) and git-lfs: optional extras
  'usr\bin\gpg*.exe', 'usr\bin\dirmngr*.exe', 'usr\bin\keyboxd.exe', 'usr\bin\kbxutil.exe', 'usr\bin\watchgnupg.exe', 'ucrt64\bin\git-lfs.exe'
)
if ($Extras) {
  $items = @(
    # Git Credential Manager (.NET, with its UI libraries) and git servers a terminal does not run
    'ucrt64\bin\git-credential-manager*', 'ucrt64\libexec\git-core\git-credential-manager*',
    'ucrt64\bin\libSkiaSharp.dll', 'ucrt64\libexec\git-core\libSkiaSharp.dll', 'ucrt64\bin\libHarfBuzzSharp.dll', 'ucrt64\libexec\git-core\libHarfBuzzSharp.dll',
    'ucrt64\bin\av_libglesv2.dll', 'ucrt64\libexec\git-core\av_libglesv2.dll', 'ucrt64\bin\msalruntime.dll', 'ucrt64\libexec\git-core\msalruntime.dll',
    'ucrt64\libexec\git-core\git-daemon.exe', 'ucrt64\libexec\git-core\git-http-backend.exe', 'ucrt64\libexec\git-core\git-http-push.exe',
    'ucrt64\libexec\git-core\git-imap-send.exe', 'ucrt64\libexec\git-core\git-remote-ftp.exe', 'ucrt64\libexec\git-core\git-remote-ftps.exe',
    'ucrt64\bin\scalar.exe', 'ucrt64\libexec\git-core\scalar.exe',
    'ucrt64\libexec\git-core\tcl*.dll', 'ucrt64\libexec\git-core\tk*.dll'
  )
}
# Licence texts that live inside the doc directories are kept: copy them to share\licenses\<package> before the docs go.
$pat = 'COPYING*', 'LICENSE*', 'LICENCE*', 'COPYRIGHT*', 'CYGWIN_LICENSE*', 'NOTICE*', 'UNLICENSE*'
foreach ($share in 'usr\share', 'ucrt64\share') {
  $docs = Join-Path $Root "$share\doc"
  if (-not (Test-Path $docs)) { continue }
  foreach ($f in Get-ChildItem $docs -Recurse -File -Include $pat -Force) {
    $rel = $f.FullName.Substring($docs.Length + 1).Split('\')
    $pkg = $rel[0]
    $dest = Join-Path $Root "$share\licenses\$pkg"
    New-Item -ItemType Directory $dest -Force | Out-Null
    $target = Join-Path $dest $f.Name
    if (-not (Test-Path $target)) { Copy-Item -LiteralPath $f.FullName -Destination $target; "kept licence file: $share\licenses\$pkg\$($f.Name) ($($f.Length) bytes, from doc\$($rel -join '\'))" }
  }
}
$total = 0L
foreach ($i in $items) {
  foreach ($m in @(Get-Item -Path (Join-Path $Root $i) -Force -ErrorAction SilentlyContinue)) {
    $n = if ($m.PSIsContainer) { (Get-ChildItem -LiteralPath $m.FullName -Recurse -File -Force | Measure-Object Length -Sum).Sum } else { $m.Length }
    Remove-Item -LiteralPath $m.FullName -Recurse -Force
    $total += [long]$n
    "{0,12:N0}  {1}" -f $n, $m.FullName.Substring($Root.Length + 1)
  }
}
"{0,12:N0}  TOTAL removed" -f $total
