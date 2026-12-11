<#
.SYNOPSIS
  Instala o XoomIt para o usuário atual (sem privilégio de administrador).

  - Copia xoomit.exe para %LOCALAPPDATA%\Programs\XoomIt (ou -InstallDir)
  - Cria atalho no Menu Iniciar (opcional: área de trabalho)
  - Registra a entrada "XoomIt" em Configurações > Aplicativos (HKCU)
  - Opcional: iniciar com o Windows (HKCU\...\Run)
  Nenhum serviço é instalado. As preferências ficam em %APPDATA%\XoomIt.
.EXAMPLE
  powershell -ExecutionPolicy Bypass -File install.ps1 -Autostart
#>
param(
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'Programs\XoomIt'),
    [switch]$Desktop,
    [switch]$Autostart,
    [switch]$NoStartMenu,
    [switch]$NoRegister,
    [switch]$Launch
)
$ErrorActionPreference = 'Stop'
$src = Join-Path $PSScriptRoot 'xoomit.exe'
if (-not (Test-Path $src)) { throw "xoomit.exe não encontrado ao lado do instalador ($PSScriptRoot)" }
$version = (Get-Item $src).VersionInfo.ProductVersion

# Encerra uma instância em execução a partir do diretório de instalação (atualização).
$exe = Join-Path $InstallDir 'xoomit.exe'
Get-Process xoomit -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | ForEach-Object {
    Write-Host "Encerrando XoomIt em execução (PID $($_.Id))"
    $_.CloseMainWindow() | Out-Null; Start-Sleep -Milliseconds 500
    if (-not $_.HasExited) { Stop-Process -Id $_.Id -Force }
}

New-Item -ItemType Directory -Force $InstallDir | Out-Null
Copy-Item $src $exe -Force
Copy-Item (Join-Path $PSScriptRoot 'uninstall.ps1') (Join-Path $InstallDir 'uninstall.ps1') -Force
foreach ($f in 'README.txt', 'LICENSE.txt') {
    $p = Join-Path $PSScriptRoot $f
    if (Test-Path $p) { Copy-Item $p (Join-Path $InstallDir $f) -Force }
}
Write-Host "Copiado para $InstallDir"

$shell = New-Object -ComObject WScript.Shell
function New-Shortcut([string]$lnk) {
    $s = $shell.CreateShortcut($lnk)
    $s.TargetPath = $exe
    $s.WorkingDirectory = $InstallDir
    $s.Description = 'XoomIt - zoom, anotação, captura e temporizador'
    $s.Save()
    Write-Host "Atalho: $lnk"
}
if (-not $NoStartMenu) { New-Shortcut (Join-Path ([Environment]::GetFolderPath('Programs')) 'XoomIt.lnk') }
if ($Desktop) { New-Shortcut (Join-Path ([Environment]::GetFolderPath('Desktop')) 'XoomIt.lnk') }

if ($Autostart) {
    Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'XoomIt' -Value "`"$exe`""
    Write-Host 'Iniciar com o Windows: ativado'
}

if (-not $NoRegister) {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\XoomIt'
    New-Item -Force $key | Out-Null
    $un = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$(Join-Path $InstallDir 'uninstall.ps1')`""
    $props = @{
        DisplayName = 'XoomIt'; DisplayVersion = "$version"; Publisher = 'XoomIt (projeto pessoal)'
        DisplayIcon = $exe; InstallLocation = $InstallDir; UninstallString = $un; NoModify = 1; NoRepair = 1
        EstimatedSize = [int]((Get-Item $exe).Length / 1KB)
    }
    foreach ($k in $props.Keys) { Set-ItemProperty $key -Name $k -Value $props[$k] }
    Write-Host 'Registrado em Configurações > Aplicativos (por usuário)'
}

Write-Host "XoomIt $version instalado." -ForegroundColor Green
if ($Launch) { Start-Process $exe }
