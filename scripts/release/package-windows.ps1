<#
.SYNOPSIS
  Gera o pacote Windows: dist\XoomIt-<versão>-windows-x86_64.zip
  Conteúdo: xoomit.exe, install.ps1, uninstall.ps1, README.txt, LICENSE.txt
#>
param([string]$Version = '0.1.0')
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
Set-Location $root

Write-Host '> cargo build --release -p xoomit --target x86_64-pc-windows-msvc'
cargo build --release -p xoomit --target x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$exe = Join-Path $root 'target\x86_64-pc-windows-msvc\release\xoomit.exe'
$pv = (Get-Item $exe).VersionInfo.ProductVersion
if ($pv -ne $Version) { throw "Versão do executável ($pv) difere da versão do pacote ($Version). Atualize resources/xoomit.rc." }

$name = "XoomIt-$Version-windows-x86_64"
$stage = Join-Path $root "dist\$name"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null

Copy-Item $exe $stage
Copy-Item installers\windows\install.ps1, installers\windows\uninstall.ps1 $stage
Copy-Item LICENSE (Join-Path $stage 'LICENSE.txt')
@"
XoomIt $Version (Windows x86_64)

Instalação por usuário (sem administrador):
  powershell -ExecutionPolicy Bypass -File install.ps1            (Menu Iniciar)
  powershell -ExecutionPolicy Bypass -File install.ps1 -Autostart (e iniciar com o Windows)
  Opções: -Desktop  -Launch  -InstallDir <pasta>

Uso portátil: basta executar xoomit.exe (aparece na bandeja do sistema).

Desinstalar: Configurações > Aplicativos > XoomIt, ou
  powershell -ExecutionPolicy Bypass -File "%LOCALAPPDATA%\Programs\XoomIt\uninstall.ps1"

Atalhos padrão: Ctrl+1 zoom, Ctrl+2 desenhar, Ctrl+3 temporizador, Ctrl+4 live zoom,
Ctrl+5 gravar tela, Ctrl+Shift+5 gravar região, Ctrl+6 recortar (copiar), Ctrl+Shift+6 recortar e salvar.

Projeto pessoal e independente; não é um produto Microsoft nem o ZoomIt oficial.
"@ | Set-Content -Encoding utf8 (Join-Path $stage 'README.txt')

$zip = Join-Path $root "dist\$name.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
Write-Host "Pacote: $zip ($([math]::Round((Get-Item $zip).Length / 1KB)) KB)" -ForegroundColor Green
