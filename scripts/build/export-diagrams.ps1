<#
.SYNOPSIS
  Valida o XML de diagrams\drawio\*.drawio e exporta cada um para diagrams\png\
  usando a CLI do draw.io Desktop.
#>
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$src = Join-Path $root 'diagrams\drawio'
$dst = Join-Path $root 'diagrams\png'
New-Item -ItemType Directory -Force $dst | Out-Null

$drawio = @($env:DRAWIO, "$env:ProgramW6432\draw.io\draw.io.exe", "$env:ProgramFiles\draw.io\draw.io.exe", "$env:LOCALAPPDATA\Programs\draw.io\draw.io.exe") |
    Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $drawio) { throw 'draw.io Desktop não encontrado (defina DRAWIO=<caminho do draw.io.exe>).' }

$files = Get-ChildItem $src -Filter *.drawio | Sort-Object Name
$bad = 0
foreach ($f in $files) {
    try {
        [xml]$x = Get-Content -Raw -Encoding utf8 $f.FullName
        if (-not $x.mxfile) { throw 'raiz <mxfile> ausente' }
    } catch {
        Write-Host "XML inválido: $($f.Name): $_" -ForegroundColor Red; $bad++; continue
    }
    $out = Join-Path $dst ($f.BaseName + '.png')
    # A CLI do draw.io é um app Electron: Start-Process -Wait garante o término.
    $p = Start-Process -FilePath $drawio -ArgumentList @('--export', '--format', 'png', '--scale', '1.5', '--border', '16', '--output', "`"$out`"", "`"$($f.FullName)`"") -Wait -PassThru -WindowStyle Hidden
    if ($p.ExitCode -ne 0 -or -not (Test-Path $out)) { Write-Host "Falha ao exportar $($f.Name)" -ForegroundColor Red; $bad++; continue }
    Write-Host ('{0,-40} -> png ({1} KB)' -f $f.Name, [math]::Round((Get-Item $out).Length / 1KB))
}
if ($bad) { exit 1 }
Write-Host "$($files.Count) diagramas validados e exportados." -ForegroundColor Green
