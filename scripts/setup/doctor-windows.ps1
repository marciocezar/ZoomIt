<#
.SYNOPSIS
  Diagnóstico do ambiente Windows para desenvolver o RustZoom (somente leitura).
  Sai com código 1 se faltar algo obrigatório (rustc, cargo, MSVC, Windows SDK).
#>
$ErrorActionPreference = 'Continue'
$missing = 0

function Show-Item([string]$name, [string]$value, [bool]$required = $false) {
    if ([string]::IsNullOrWhiteSpace($value)) {
        $tag = if ($required) { 'FALTA (obrigatório)' } else { 'ausente (opcional)' }
        if ($required) { $script:missing++ }
        Write-Host ('  {0,-26} {1}' -f $name, $tag) -ForegroundColor ($(if ($required) { 'Red' } else { 'Yellow' }))
    } else {
        Write-Host ('  {0,-26} {1}' -f $name, $value)
    }
}
function First-Line([scriptblock]$sb) {
    try { $o = & $sb 2>&1 | Select-Object -First 1; if ($o) { "$o".Trim() } } catch { $null }
}
function Cmd-Path([string]$n) { (Get-Command $n -ErrorAction SilentlyContinue | Select-Object -First 1).Source }

Write-Host 'RustZoom - diagnóstico do host Windows' -ForegroundColor Cyan
$os = Get-CimInstance Win32_OperatingSystem
Show-Item 'Sistema' "$($os.Caption) $($os.Version) build $($os.BuildNumber)" $true
$arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
Show-Item 'Arquitetura' "$arch (PowerShell $(if ([Environment]::Is64BitProcess) { '64' } else { '32' })-bit)" $true
Show-Item 'PowerShell' "$($PSVersionTable.PSVersion)"

Write-Host 'Rust' -ForegroundColor Cyan
Show-Item 'rustc' (First-Line { rustc --version }) $true
Show-Item 'cargo' (First-Line { cargo --version }) $true
Show-Item 'rustup' (First-Line { rustup --version }) $false
$targets = (rustup target list --installed 2>$null) -join ', '
Show-Item 'Targets instalados' $targets
Show-Item 'rustfmt' (First-Line { rustfmt --version })
Show-Item 'clippy' (First-Line { cargo clippy --version })

Write-Host 'Toolchain MSVC / SDK' -ForegroundColor Cyan
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = $null
if (Test-Path $vswhere) {
    $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
}
Show-Item 'Visual C++ Build Tools' $vs $true
$sdkRoot = 'C:\Program Files (x86)\Windows Kits\10\Include'
$sdk = if (Test-Path $sdkRoot) { (Get-ChildItem $sdkRoot -Directory | Sort-Object Name | Select-Object -Last 1).Name }
Show-Item 'Windows SDK' $sdk $true
$dumpbin = if ($vs) { Get-ChildItem (Join-Path $vs 'VC\Tools\MSVC') -Recurse -Filter dumpbin.exe -ErrorAction SilentlyContinue | Where-Object FullName -match 'Hostx64\\x64' | Select-Object -First 1 -ExpandProperty FullName }
Show-Item 'dumpbin (análise PE)' $dumpbin

Write-Host 'Ferramentas' -ForegroundColor Cyan
Show-Item 'git' (First-Line { git --version })
Show-Item 'make' (First-Line { make --version })
Show-Item 'cmake' (First-Line { cmake --version })
Show-Item 'python' (First-Line { python --version })
Show-Item 'node' (First-Line { node --version })
Show-Item 'java' (First-Line { cmd /c 'java -version 2>&1' })
$drawio = @("$env:ProgramW6432\draw.io\draw.io.exe", "$env:ProgramFiles\draw.io\draw.io.exe", "$env:LOCALAPPDATA\Programs\draw.io\draw.io.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
Show-Item 'draw.io Desktop' $drawio
Show-Item 'Ghidra (GHIDRA_INSTALL_DIR)' $env:GHIDRA_INSTALL_DIR
Show-Item 'REA (rea-agents)' (Cmd-Path 'rea')

Write-Host 'Referência' -ForegroundColor Cyan
$ref = @((Join-Path $PSScriptRoot '..\..\ZoomIt64.exe'), 'C:\_code\ZoomIt\ZoomIt64.exe') | Where-Object { Test-Path $_ } | Select-Object -First 1
Show-Item 'ZoomIt64.exe' $ref

Write-Host ''
if ($missing -gt 0) {
    Write-Host "$missing item(ns) obrigatório(s) ausente(s). Veja docs/development/Setup_Windows.md" -ForegroundColor Red
    exit 1
}
Write-Host 'Ambiente pronto para compilar o RustZoom.' -ForegroundColor Green
