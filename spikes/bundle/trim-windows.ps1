# Remove from an extracted PortableGit what a terminal does not need. Prints bytes removed per item.
# Usage: trim-windows.ps1 -Root DIR
param([Parameter(Mandatory)][string]$Root)
$items = @(
  # launchers and docs of the Git for Windows distribution itself
  'git-bash.exe', 'git-cmd.exe', 'post-install.bat', 'ReleaseNotes.html', 'README.portable',
  # terminal emulator and editors: the app brings its own terminal
  'usr\bin\mintty.exe', 'usr\share\mintty', 'usr\bin\vim.exe', 'usr\bin\vimdiff.exe', 'usr\bin\vi.exe', 'usr\bin\view.exe', 'usr\bin\ex.exe',
  'usr\bin\rvim.exe', 'usr\bin\rview.exe', 'usr\bin\xxd.exe', 'usr\share\vim',
  # documentation, man pages, translations
  'usr\share\doc', 'usr\share\man', 'usr\share\info', 'usr\share\locale', 'usr\share\bash-completion',
  'mingw64\share\doc', 'mingw64\share\man', 'mingw64\share\info', 'mingw64\share\locale',
  # Tcl/Tk programs (git gui, gitk)
  'mingw64\share\git-gui', 'mingw64\share\gitk', 'mingw64\share\gitweb', 'mingw64\bin\gitk', 'mingw64\bin\git-gui.exe',
  'mingw64\libexec\git-core\git-gui', 'mingw64\libexec\git-core\git-gui--askpass', 'mingw64\libexec\git-core\git-citool',
  'mingw64\lib\tcl8*', 'mingw64\lib\tk8*', 'mingw64\lib\tcl*.dll', 'mingw64\bin\wish*.exe', 'mingw64\bin\tcl*.dll', 'mingw64\bin\tk*.dll',
  # Perl and the git commands written in Perl
  'usr\bin\perl*.exe', 'usr\bin\*perl*', 'usr\lib\perl5', 'usr\share\perl5', 'mingw64\lib\perl5', 'mingw64\share\perl5',
  'mingw64\libexec\git-core\git-add--interactive', 'mingw64\libexec\git-core\git-archimport', 'mingw64\libexec\git-core\git-cvsexportcommit',
  'mingw64\libexec\git-core\git-cvsimport', 'mingw64\libexec\git-core\git-cvsserver', 'mingw64\libexec\git-core\git-send-email',
  'mingw64\libexec\git-core\git-svn', 'mingw64\libexec\git-core\git-instaweb',
  # gpg (commit signing) and git-lfs: optional extras
  'usr\bin\gpg*.exe', 'usr\bin\dirmngr*.exe', 'usr\bin\keyboxd.exe', 'usr\bin\kbxutil.exe', 'usr\bin\watchgnupg.exe', 'mingw64\bin\git-lfs.exe'
)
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
