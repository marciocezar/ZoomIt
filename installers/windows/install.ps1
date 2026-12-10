<#
.SYNOPSIS
  Instala o RustZoom para o usuário atual (sem privilégio de administrador).

  - Copia rustzoom.exe para %LOCALAPPDATA%\Programs\RustZoom (ou -InstallDir)
  - Cria atalho no Menu Iniciar (opcional: área de trabalho)
  - Registra a entrada "RustZoom" em Configurações > Aplicativos (HKCU)
  - Opcional: iniciar com o Windows (HKCU\...\Run)
  Nenhum serviço é instalado. As preferências ficam em %APPDATA%\RustZoom.
.EXAMPLE
  powershell -ExecutionPolicy Bypass -File install.ps1 -Autostart
#>
param(
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'Programs\RustZoom'),
    [switch]$Desktop,
    [switch]$Autostart,
    [switch]$NoStartMenu,
    [switch]$NoRegister,
    [switch]$Launch
)
$ErrorActionPreference = 'Stop'
$src = Join-Path $PSScriptRoot 'rustzoom.exe'
if (-not (Test-Path $src)) { throw "rustzoom.exe não encontrado ao lado do instalador ($PSScriptRoot)" }
$version = (Get-Item $src).VersionInfo.ProductVersion

# Encerra uma instância em execução a partir do diretório de instalação (atualização).
$exe = Join-Path $InstallDir 'rustzoom.exe'
Get-Process rustzoom -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | ForEach-Object {
    Write-Host "Encerrando RustZoom em execução (PID $($_.Id))"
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
    $s.Description = 'RustZoom - zoom, anotação, captura e temporizador'
    $s.Save()
    Write-Host "Atalho: $lnk"
}
if (-not $NoStartMenu) { New-Shortcut (Join-Path ([Environment]::GetFolderPath('Programs')) 'RustZoom.lnk') }
if ($Desktop) { New-Shortcut (Join-Path ([Environment]::GetFolderPath('Desktop')) 'RustZoom.lnk') }

if ($Autostart) {
    Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'RustZoom' -Value "`"$exe`""
    Write-Host 'Iniciar com o Windows: ativado'
}

if (-not $NoRegister) {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\RustZoom'
    New-Item -Force $key | Out-Null
    $un = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$(Join-Path $InstallDir 'uninstall.ps1')`""
    $props = @{
        DisplayName = 'RustZoom'; DisplayVersion = "$version"; Publisher = 'RustZoom (projeto pessoal)'
        DisplayIcon = $exe; InstallLocation = $InstallDir; UninstallString = $un; NoModify = 1; NoRepair = 1
        EstimatedSize = [int]((Get-Item $exe).Length / 1KB)
    }
    foreach ($k in $props.Keys) { Set-ItemProperty $key -Name $k -Value $props[$k] }
    Write-Host 'Registrado em Configurações > Aplicativos (por usuário)'
}

Write-Host "RustZoom $version instalado." -ForegroundColor Green
if ($Launch) { Start-Process $exe }
