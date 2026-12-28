# Apparent bytes and file count of a tree, plus the biggest directories (depth 1 and 2).
# Usage: measure.ps1 -Path DIR [-Label TEXT] [-Top 25]
param([Parameter(Mandatory)][string]$Path, [string]$Label = "", [int]$Top = 25)
$root = (Resolve-Path -LiteralPath $Path).Path.TrimEnd('\')
$files = [System.IO.Directory]::EnumerateFiles($root, '*', [System.IO.SearchOption]::AllDirectories) | ForEach-Object { [pscustomobject]@{ P = $_; L = ([System.IO.FileInfo]$_).Length } }
$sum = ($files | Measure-Object L -Sum).Sum
"{0} bytes {1} files {2}  {3}" -f $Label, $sum, ($files | Measure-Object).Count, $root
$by = @{}
foreach ($f in $files) {
  $rel = $f.P.Substring($root.Length + 1).Split('\')
  foreach ($d in 1, 2) { if ($rel.Count -gt $d) { $k = ($rel[0..($d - 1)] -join '/'); $by[$k] = [long]$by[$k] + $f.L } }
}
$by.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First $Top | ForEach-Object { "{0,12:N0}  {1}" -f $_.Value, $_.Key }
