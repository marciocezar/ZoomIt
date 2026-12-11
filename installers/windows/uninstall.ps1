<#
.SYNOPSIS
  Remove o XoomIt instalado por install.ps1 (por usuário).
  Preserva %APPDATA%\XoomIt (preferências e log) a menos que -RemoveSettings.
  Capturas e gravações do usuário NUNCA são apagadas.
#>
param(
    [string]$InstallDir = $PSScriptRoot,
    [switch]$RemoveSettings
)
$ErrorActionPreference = 'Continue'
$exe = Join-Path $InstallDir 'xoomit.exe'
if (-not (Test-Path $exe)) { Write-Host "xoomit.exe não encontrado em $InstallDir"; exit 1 }

Get-Process xoomit -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | ForEach-Object {
    Write-Host "Encerrando XoomIt (PID $($_.Id))"
    Stop-Process -Id $_.Id -Force
    $_.WaitForExit(3000) | Out-Null
}

foreach ($lnk in (Join-Path ([Environment]::GetFolderPath('Programs')) 'XoomIt.lnk'),
                 (Join-Path ([Environment]::GetFolderPath('Desktop')) 'XoomIt.lnk')) {
    # Só remove atalhos que apontam para ESTA instalação.
    if ((Test-Path $lnk) -and ((New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath -eq $exe)) {
        Remove-Item $lnk -Force; Write-Host "Removido: $lnk"
    }
}
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$cur = (Get-ItemProperty $run -Name XoomIt -ErrorAction SilentlyContinue).XoomIt
if ($cur -and $cur -like "*$exe*") { Remove-ItemProperty $run -Name XoomIt; Write-Host 'Removido de Iniciar com o Windows' }
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\XoomIt'
if ((Test-Path $key) -and ((Get-ItemProperty $key).InstallLocation -eq $InstallDir)) { Remove-Item $key -Recurse -Force; Write-Host 'Entrada de Aplicativos removida' }

# Remove apenas os arquivos que o instalador criou.
foreach ($f in 'xoomit.exe', 'README.txt', 'LICENSE.txt', 'uninstall.ps1') {
    $p = Join-Path $InstallDir $f
    if (Test-Path $p) { Remove-Item $p -Force }
}
if (-not (Get-ChildItem $InstallDir -Force -ErrorAction SilentlyContinue)) { Remove-Item $InstallDir -Force }

if ($RemoveSettings) {
    $cfg = Join-Path $env:APPDATA 'XoomIt'
    if (Test-Path $cfg) { Remove-Item $cfg -Recurse -Force; Write-Host "Preferências removidas: $cfg" }
}
Write-Host 'XoomIt desinstalado.' -ForegroundColor Green
