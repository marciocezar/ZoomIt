<#
.SYNOPSIS
  Gera dist\SHA256SUMS.txt (formato compatível com `shasum -a 256 -c`).
#>
$ErrorActionPreference = 'Stop'
$dist = Join-Path (Resolve-Path (Join-Path $PSScriptRoot '..\..')) 'dist'
if (-not (Test-Path $dist)) { throw 'dist\ não existe: rode make package-windows antes.' }
$files = Get-ChildItem $dist -File | Where-Object { $_.Name -ne 'SHA256SUMS.txt' -and $_.Extension -in '.zip', '.dmg', '.exe' }
if (-not $files) { throw 'Nenhum pacote (.zip/.dmg/.exe) em dist\.' }
$lines = foreach ($f in $files) { '{0}  {1}' -f (Get-FileHash $f.FullName -Algorithm SHA256).Hash.ToLower(), $f.Name }
[IO.File]::WriteAllLines((Join-Path $dist 'SHA256SUMS.txt'), [string[]]$lines)
$lines | ForEach-Object { Write-Host $_ }
