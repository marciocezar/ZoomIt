<#
.SYNOPSIS
  Wrapper PowerShell equivalente ao Makefile, para Windows sem GNU Make.
.EXAMPLE
  .\make.ps1 build
  .\make.ps1 reference-info -ZoomIt .\ZoomIt64.exe
  .\make.ps1 publish -NewVersion 0.2.0   # pacote Windows em downloads/, commit, tag e push
#>
param(
    [Parameter(Position = 0)][string]$Target = 'help',
    [string]$ZoomIt = (Join-Path $PSScriptRoot 'ZoomIt64.exe'),
    [string]$NewVersion = '',
    [switch]$NoPush,
    [switch]$NoLinux
)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$Version = '0.2.0'

function Invoke-Step([string]$exe, [string[]]$argv) {
    & $exe @argv
    if ($LASTEXITCODE -ne 0) { throw "$exe $($argv -join ' ') falhou (código $LASTEXITCODE)" }
}
function Invoke-Script([string]$path, [string[]]$argv = @()) {
    Invoke-Step 'powershell.exe' (@('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $path) + $argv)
}
function Stop-NeedMac { throw "O alvo '$Target' exige um Mac (macOS). Host atual: Windows." }
function Stop-NeedLinux { throw "O alvo '$Target' exige Linux. Host atual: Windows (use test-linux-docker)." }

switch ($Target) {
    'help' {
        Write-Host "XoomIt $Version - wrapper PowerShell (host: windows)"
        Write-Host 'doctor | doctor-windows | setup-windows | reference-info | rea-check | ghidra-check'
        Write-Host 'build | build-windows | check-macos | check-linux | test-linux-docker | run | test | smoke-windows | lint | fmt | fmt-check'
        Write-Host 'package-windows | release | checksums | docs | diagrams | icons | clean'
        Write-Host 'set-version -NewVersion x.y.z | publish -NewVersion x.y.z [-NoPush] [-NoLinux]'
        Write-Host '(doctor-macos, setup-macos, build-macos e package-macos exigem um Mac)'
        Write-Host '(os demais alvos *-linux exigem Linux)'
    }
    { $_ -in 'doctor', 'doctor-windows' } { Invoke-Script scripts/setup/doctor-windows.ps1 }
    'setup-windows' { Invoke-Script scripts/setup/setup-windows.ps1 }
    'reference-info' { Invoke-Script scripts/analysis/reference-info.ps1 @('-Path', $ZoomIt) }
    'rea-check' { Invoke-Script scripts/analysis/tools-check.ps1 @('-Tool', 'rea') }
    'ghidra-check' { Invoke-Script scripts/analysis/tools-check.ps1 @('-Tool', 'ghidra') }
    'build' { Invoke-Step cargo @('build', '--release', '--workspace') }
    'build-windows' { Invoke-Step cargo @('build', '--release', '--workspace', '--target', 'x86_64-pc-windows-msvc') }
    'check-macos' {
        Invoke-Step cargo @('check', '-p', 'xoomit', '--target', 'aarch64-apple-darwin')
        Invoke-Step cargo @('clippy', '-p', 'xoomit', '--target', 'aarch64-apple-darwin', '--', '-D', 'warnings')
    }
    'check-linux' {
        Invoke-Step cargo @('check', '-p', 'xoomit', '--all-targets', '--target', 'x86_64-unknown-linux-gnu')
        Invoke-Step cargo @('clippy', '-p', 'xoomit', '--all-targets', '--target', 'x86_64-unknown-linux-gnu', '--', '-D', 'warnings')
    }
    'test-linux-docker' { Invoke-Step sh @('scripts/test/linux-docker.sh') }
    'run' { Invoke-Step cargo @('run', '--release', '-p', 'xoomit') }
    'test' { Invoke-Step cargo @('test', '--workspace') }
    'smoke-windows' { Invoke-Script scripts/test/windows-smoke.ps1 }
    'lint' { Invoke-Step cargo @('clippy', '--workspace', '--all-targets', '--', '-D', 'warnings') }
    'fmt' { Invoke-Step cargo @('fmt', '--all') }
    'fmt-check' { Invoke-Step cargo @('fmt', '--all', '--', '--check') }
    'package-windows' { Invoke-Script scripts/release/package-windows.ps1 @('-Version', $Version) }
    'set-version' {
        $v = if ($NewVersion) { $NewVersion } else { $Version }
        Invoke-Step python @('scripts/release/release.py', 'version', $v)
    }
    'publish' {
        $v = if ($NewVersion) { $NewVersion } else { $Version }
        $a = @('scripts/release/release.py', 'publish', $v)
        if ($NoPush) { $a += '--no-push' }
        if ($NoLinux) { $a += '--no-linux' }
        Invoke-Step python $a
    }
    'checksums' { Invoke-Script scripts/release/checksums.ps1 }
    'release' {
        foreach ($t in 'fmt-check', 'lint', 'test', 'package-windows', 'checksums') { & $PSCommandPath $t }
    }
    'docs' {
        Invoke-Step cargo @('doc', '--workspace', '--no-deps')
        Invoke-Step python @('scripts/build/check_docs.py')
    }
    'diagrams' { Invoke-Script scripts/build/export-diagrams.ps1 }
    'icons' { Invoke-Step cargo @('run', '--release', '-p', 'xoomit-render', '--example', 'make_icons') }
    'clean' {
        Invoke-Step cargo @('clean')
        if (Test-Path dist) { Remove-Item -Recurse -Force dist }
    }
    { $_ -in 'doctor-macos', 'setup-macos', 'build-macos', 'package-macos', 'install-macos', 'uninstall-macos' } { Stop-NeedMac }
    { $_ -in 'doctor-linux', 'setup-linux', 'build-linux', 'smoke-linux', 'selftest-linux', 'package-linux', 'install-linux', 'uninstall-linux' } { Stop-NeedLinux }
    default { throw "Alvo desconhecido: $Target (use .\make.ps1 help)" }
}
