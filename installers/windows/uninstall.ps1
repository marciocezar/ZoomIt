<#
.SYNOPSIS
  Remove o RustZoom instalado por install.ps1 (por usuário).
  Preserva %APPDATA%\RustZoom (preferências e log) a menos que -RemoveSettings.
  Capturas e gravações do usuário NUNCA são apagadas.
#>
param(
    [string]$InstallDir = $PSScriptRoot,
    [switch]$RemoveSettings
)
$ErrorActionPreference = 'Continue'
$exe = Join-Path $InstallDir 'rustzoom.exe'
if (-not (Test-Path $exe)) { Write-Host "rustzoom.exe não encontrado em $InstallDir"; exit 1 }

Get-Process rustzoom -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | ForEach-Object {
    Write-Host "Encerrando RustZoom (PID $($_.Id))"
    Stop-Process -Id $_.Id -Force
    $_.WaitForExit(3000) | Out-Null
}

foreach ($lnk in (Join-Path ([Environment]::GetFolderPath('Programs')) 'RustZoom.lnk'),
                 (Join-Path ([Environment]::GetFolderPath('Desktop')) 'RustZoom.lnk')) {
    # Só remove atalhos que apontam para ESTA instalação.
    if ((Test-Path $lnk) -and ((New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath -eq $exe)) {
        Remove-Item $lnk -Force; Write-Host "Removido: $lnk"
    }
}
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$cur = (Get-ItemProperty $run -Name RustZoom -ErrorAction SilentlyContinue).RustZoom
if ($cur -and $cur -like "*$exe*") { Remove-ItemProperty $run -Name RustZoom; Write-Host 'Removido de Iniciar com o Windows' }
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\RustZoom'
if ((Test-Path $key) -and ((Get-ItemProperty $key).InstallLocation -eq $InstallDir)) { Remove-Item $key -Recurse -Force; Write-Host 'Entrada de Aplicativos removida' }

# Remove apenas os arquivos que o instalador criou.
foreach ($f in 'rustzoom.exe', 'README.txt', 'LICENSE.txt', 'uninstall.ps1') {
    $p = Join-Path $InstallDir $f
    if (Test-Path $p) { Remove-Item $p -Force }
}
if (-not (Get-ChildItem $InstallDir -Force -ErrorAction SilentlyContinue)) { Remove-Item $InstallDir -Force }

if ($RemoveSettings) {
    $cfg = Join-Path $env:APPDATA 'RustZoom'
    if (Test-Path $cfg) { Remove-Item $cfg -Recurse -Force; Write-Host "Preferências removidas: $cfg" }
}
Write-Host 'RustZoom desinstalado.' -ForegroundColor Green
