<#
.SYNOPSIS
  Verifica (somente leitura) se Ghidra e REA estão disponíveis. Nunca instala nada.
  Código de saída: 0 = disponível; 1 = ausente ou incompleto.
.PARAMETER Tool
  ghidra | rea
#>
param([Parameter(Mandatory)][ValidateSet('ghidra', 'rea')][string]$Tool)
$ErrorActionPreference = 'Continue'

function Get-JavaMajor([string]$javaExe) {
    if (-not $javaExe) { return @(0, 'java não encontrado') }
    $v = cmd /c "`"$javaExe`" -version 2>&1" | Select-Object -First 1
    if ($v -match '"(\d+)(\.(\d+))?') {
        $major = [int]$Matches[1]
        if ($major -eq 1) { $major = [int]$Matches[3] } # "1.8.0" => 8
        return @($major, "$v ($javaExe)")
    }
    return @(0, 'java não encontrado')
}

function Find-Java {
    # Ordem: JAVA_HOME, JDKs em %USERPROFILE%\tools, java do PATH.
    $homes = @($env:JAVA_HOME) + (Get-ChildItem "$env:USERPROFILE\tools\jdk-*" -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending | ForEach-Object FullName)
    foreach ($h in $homes) { if ($h -and (Test-Path "$h\bin\java.exe")) { return "$h\bin\java.exe" } }
    $c = Get-Command java -ErrorAction SilentlyContinue
    if ($c) { return $c.Source }
    return $null
}

if ($Tool -eq 'ghidra') {
    $candidates = @($env:GHIDRA_INSTALL_DIR) + (Get-ChildItem 'C:\ghidra*', "$env:USERPROFILE\ghidra*", "$env:USERPROFILE\tools\ghidra*" -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending | ForEach-Object FullName)
    $ghidra = $candidates | Where-Object { $_ -and (Test-Path (Join-Path $_ 'ghidraRun.bat')) } | Select-Object -First 1
    $java = Get-JavaMajor (Find-Java)
    Write-Host "Java: $($java[1])"
    if (-not $ghidra) {
        Write-Host 'Ghidra não encontrado (defina GHIDRA_INSTALL_DIR se estiver em outro local).' -ForegroundColor Yellow
        Write-Host 'Instalação controlada (exige autorização): ver docs/reverse-engineering/Ghidra.md'
        exit 1
    }
    Write-Host "Ghidra encontrado: $ghidra" -ForegroundColor Green
    $props = Join-Path $ghidra 'Ghidra\application.properties'
    $min = 21
    if (Test-Path $props) {
        Select-String -Path $props -Pattern 'application.version' | ForEach-Object { Write-Host "  $($_.Line)" }
        $m = Select-String -Path $props -Pattern '^application.java.min=(\d+)' | Select-Object -First 1
        if ($m) { $min = [int]$m.Matches[0].Groups[1].Value }
    }
    if ($java[0] -ge $min) { Write-Host "JDK $($java[0]) atende ao mínimo $min." -ForegroundColor Green; exit 0 }
    Write-Host "Esta versão do Ghidra exige JDK $min ou superior." -ForegroundColor Yellow
    exit 1
}

# REA
$node = (Get-Command node -ErrorAction SilentlyContinue)
Write-Host "Node.js: $(if ($node) { node --version } else { 'ausente' })"
$local = "$env:USERPROFILE\tools\rea\node_modules\rea-agents\package.json"
$found = $null
if (Test-Path $local) { $found = "$local (versão $((Get-Content $local -Raw | ConvertFrom-Json).version))" }
elseif (Get-Command rea -ErrorAction SilentlyContinue) { $found = (Get-Command rea).Source }
elseif (Get-Command npm -ErrorAction SilentlyContinue) { $g = npm ls -g --depth=0 2>$null | Select-String 'rea-agents'; if ($g) { $found = "$g" } }
$cfg = "$env:USERPROFILE\.claude.json"
$registered = (Test-Path $cfg) -and ((Get-Content $cfg -Raw | ConvertFrom-Json).mcpServers.rea -ne $null)
Write-Host "Registro MCP 'rea' no Claude Code: $(if ($registered) { 'sim' } else { 'não' })"
if ($found) {
    Write-Host "REA encontrado: $found" -ForegroundColor Green
    exit 0
}
Write-Host 'REA (rea-agents) não instalado.' -ForegroundColor Yellow
Write-Host 'Instalação controlada (exige autorização, altera configuração MCP do Claude Code): ver docs/reverse-engineering/REA.md'
exit 1
