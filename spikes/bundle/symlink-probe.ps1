# What does `ln -s` do with the bundled MSYS bash for a standard (non-admin) user, by MSYS=winsymlinks mode,
# with Developer Mode off and then on? Also the same as the runner's own (administrator) account.
# Usage: symlink-probe.ps1 -Bundle DIR      Every failure is printed, not hidden; the step is allowed to fail.
param([Parameter(Mandatory)][string]$Bundle)
$ErrorActionPreference = 'Continue'
$k = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock'
function DevMode { $v = (Get-ItemProperty $k -ErrorAction SilentlyContinue).AllowDevelopmentWithoutDevLicense; if ($null -eq $v) { 'unset' } else { $v } }
"developer mode value (AllowDevelopmentWithoutDevLicense): $(DevMode)"
"runner account: $(whoami) ; symlink privilege line: $((whoami /priv | Select-String 'SymbolicLink') -join ' ')"

$base = 'C:\tbprobe'
Remove-Item $base -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory "$base\work", "$base\home" -Force | Out-Null
robocopy $Bundle "$base\bundle" /E /NFL /NDL /NJH /NJS /NP | Out-Null
icacls $base /grant 'Everyone:(OI)(CI)F' /T /Q | Out-Null
@'
export PATH=/usr/bin HOME=/c/tbprobe/home MSYS2_ARG_CONV_EXCL='*'
mode="$1"
cd /c/tbprobe/work && rm -rf t && mkdir t && cd t
echo target > target
if [ "$mode" = default ]; then unset MSYS; else export MSYS="winsymlinks:$mode"; fi
ln -s target link; echo "ln rc=$?"; echo "dir: $(ls -A | tr '\n' ' ')"
if [ -L link ]; then echo "is-symlink=yes readlink=$(readlink link)"; else echo "is-symlink=no first-line=$(head -n 1 link 2>&1)"; fi
/c/Windows/System32/whoami.exe /priv | grep -i symboliclink || echo "no symlink privilege in token"
'@ | Set-Content -Encoding ascii -NoNewline "$base\p.sh"

$pw = [guid]::NewGuid().ToString('N') + 'aA1!'
$sec = ConvertTo-SecureString $pw -AsPlainText -Force
New-LocalUser -Name tbuser -Password $sec -PasswordNeverExpires | Out-Null
Add-LocalGroupMember -Group Users -Member tbuser
$cred = New-Object System.Management.Automation.PSCredential('.\tbuser', $sec)
$bash = "$base\bundle\usr\bin\bash.exe"

function Probe($who, $mode) {
  "--- $who, MSYS=winsymlinks:$mode, developer mode $(DevMode)"
  if ($who -eq 'standard-user') {
    Remove-Item "$base\o.txt", "$base\e.txt" -ErrorAction SilentlyContinue
    try {
      Start-Process -FilePath $bash -ArgumentList @("$base\p.sh", $mode) -Credential $cred -WorkingDirectory "$base\work" `
        -RedirectStandardOutput "$base\o.txt" -RedirectStandardError "$base\e.txt" -Wait -ErrorAction Stop
    } catch { "could not start as tbuser: $($_.Exception.Message)" }
    if (Test-Path "$base\o.txt") { Get-Content "$base\o.txt" }
    if (Test-Path "$base\e.txt") { Get-Content "$base\e.txt" | Select-Object -First 3 }
  } else {
    & $bash "$base\p.sh" $mode 2>&1
  }
}
if (-not (Test-Path $k)) { New-Item $k -Force | Out-Null }
Set-ItemProperty $k -Name AllowDevelopmentWithoutDevLicense -Value 0 -Type DWord
"developer mode turned off (the hosted runner has it on): $(DevMode)"
foreach ($m in 'default', 'nativestrict', 'native') { Probe 'standard-user' $m }
foreach ($m in 'default', 'nativestrict') { Probe 'runner-admin' $m }

Set-ItemProperty $k -Name AllowDevelopmentWithoutDevLicense -Value 1 -Type DWord
"developer mode turned on: $(DevMode)"
foreach ($m in 'default', 'nativestrict', 'native') { Probe 'standard-user' $m }
Set-ItemProperty $k -Name AllowDevelopmentWithoutDevLicense -Value 0 -Type DWord
