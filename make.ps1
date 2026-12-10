<#
.SYNOPSIS
  Wrapper PowerShell equivalente ao Makefile, para Windows sem GNU Make.
.EXAMPLE
  .\make.ps1 build
  .\make.ps1 reference-info -ZoomIt .\ZoomIt64.exe
#>
param(
    [Parameter(Position = 0)][string]$Target = 'help',
    [string]$ZoomIt = (Join-Path $PSScriptRoot 'ZoomIt64.exe')
)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$Version = '0.1.0'

function Invoke-Step([string]$exe, [string[]]$argv) {
    & $exe @argv
    if ($LASTEXITCODE -ne 0) { throw "$exe $($argv -join ' ') falhou (código $LASTEXITCODE)" }
}
function Invoke-Script([string]$path, [string[]]$argv = @()) {
    Invoke-Step 'powershell.exe' (@('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $path) + $argv)
}
function Stop-NeedMac { throw "O alvo '$Target' exige um Mac (macOS). Host atual: Windows." }

switch ($Target) {
    'help' {
        Write-Host "RustZoom $Version - wrapper PowerShell (host: windows)"
        Write-Host 'doctor | doctor-windows | setup-windows | reference-info | rea-check | ghidra-check'
        Write-Host 'build | build-windows | check-macos | run | test | smoke-windows | lint | fmt | fmt-check'
        Write-Host 'package-windows | release | checksums | docs | diagrams | icons | clean'
        Write-Host '(doctor-macos, setup-macos, build-macos e package-macos exigem um Mac)'
    }
    { $_ -in 'doctor', 'doctor-windows' } { Invoke-Script scripts/setup/doctor-windows.ps1 }
    'setup-windows' { Invoke-Script scripts/setup/setup-windows.ps1 }
    'reference-info' { Invoke-Script scripts/analysis/reference-info.ps1 @('-Path', $ZoomIt) }
    'rea-check' { Invoke-Script scripts/analysis/tools-check.ps1 @('-Tool', 'rea') }
    'ghidra-check' { Invoke-Script scripts/analysis/tools-check.ps1 @('-Tool', 'ghidra') }
    'build' { Invoke-Step cargo @('build', '--release', '--workspace') }
    'build-windows' { Invoke-Step cargo @('build', '--release', '--workspace', '--target', 'x86_64-pc-windows-msvc') }
    'check-macos' {
        Invoke-Step cargo @('check', '-p', 'rustzoom', '--target', 'aarch64-apple-darwin')
        Invoke-Step cargo @('clippy', '-p', 'rustzoom', '--target', 'aarch64-apple-darwin', '--', '-D', 'warnings')
    }
    'run' { Invoke-Step cargo @('run', '--release', '-p', 'rustzoom') }
    'test' { Invoke-Step cargo @('test', '--workspace') }
    'smoke-windows' { Invoke-Script scripts/test/windows-smoke.ps1 }
    'lint' { Invoke-Step cargo @('clippy', '--workspace', '--all-targets', '--', '-D', 'warnings') }
    'fmt' { Invoke-Step cargo @('fmt', '--all') }
    'fmt-check' { Invoke-Step cargo @('fmt', '--all', '--', '--check') }
    'package-windows' { Invoke-Script scripts/release/package-windows.ps1 @('-Version', $Version) }
    'checksums' { Invoke-Script scripts/release/checksums.ps1 }
    'release' {
        foreach ($t in 'fmt-check', 'lint', 'test', 'package-windows', 'checksums') { & $PSCommandPath $t }
    }
    'docs' {
        Invoke-Step cargo @('doc', '--workspace', '--no-deps')
        Invoke-Step python @('scripts/build/check_docs.py')
    }
    'diagrams' { Invoke-Script scripts/build/export-diagrams.ps1 }
    'icons' { Invoke-Step cargo @('run', '--release', '-p', 'rustzoom-render', '--example', 'make_icons') }
    'clean' {
        Invoke-Step cargo @('clean')
        if (Test-Path dist) { Remove-Item -Recurse -Force dist }
    }
    { $_ -in 'doctor-macos', 'setup-macos', 'build-macos', 'package-macos' } { Stop-NeedMac }
    default { throw "Alvo desconhecido: $Target (use .\make.ps1 help)" }
}
