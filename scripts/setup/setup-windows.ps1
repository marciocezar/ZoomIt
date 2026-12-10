<#
.SYNOPSIS
  Prepara o host Windows para compilar o RustZoom.
  Só altera a toolchain Rust do usuário (componentes/targets do rustup).
  Não instala Visual Studio, SDK, Java, Ghidra ou REA: apenas explica como.
.PARAMETER WithMacTarget
  Também instala o rust-std de aarch64-apple-darwin, para `make check-macos`.
#>
param([switch]$WithMacTarget)
$ErrorActionPreference = 'Stop'

if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) {
    Write-Host 'rustup não encontrado. Instale pelo site oficial: https://rustup.rs (rustup-init.exe).' -ForegroundColor Red
    exit 1
}
Write-Host '> rustup component add rustfmt clippy'
rustup component add rustfmt clippy
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if ($WithMacTarget) {
    Write-Host '> rustup target add aarch64-apple-darwin   (só para type-check; reversível com rustup target remove)'
    rustup target add aarch64-apple-darwin
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$hasVc = (Test-Path $vswhere) -and (& $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
if (-not $hasVc) {
    Write-Host ''
    Write-Host 'Visual C++ Build Tools não encontrado. Instale manualmente (exige confirmação do usuário):' -ForegroundColor Yellow
    Write-Host '  winget install Microsoft.VisualStudio.2022.BuildTools --override "--add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"'
}
Write-Host ''
Write-Host 'Pronto. Rode "make doctor" para conferir o ambiente.' -ForegroundColor Green
