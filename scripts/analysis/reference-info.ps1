<#
.SYNOPSIS
  Coleta informações estáticas (somente leitura) do executável de referência.
  NÃO executa, NÃO modifica e NÃO copia o binário. Gera texto em reports/reference/.
.PARAMETER Path
  Caminho do ZoomIt64.exe (ou outro PE a estudar).
#>
param([Parameter(Mandatory)][string]$Path)
$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $Path)) {
    Write-Host "Arquivo não encontrado: $Path" -ForegroundColor Red
    Write-Host 'Informe o caminho: make reference-info ZOOMIT=C:/caminho/ZoomIt64.exe'
    exit 1
}
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$out = Join-Path $root 'reports\reference'
New-Item -ItemType Directory -Force $out | Out-Null

$item = Get-Item -LiteralPath $Path
$hash = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
$vi = $item.VersionInfo
$sig = Get-AuthenticodeSignature -LiteralPath $Path

$summary = @"
Arquivo        : $($item.FullName)
Tamanho        : $($item.Length) bytes
SHA-256        : $hash
Produto        : $($vi.ProductName)
Descrição      : $($vi.FileDescription)
Versão arquivo : $($vi.FileVersion)
Versão produto : $($vi.ProductVersion)
Empresa        : $($vi.CompanyName)
Copyright      : $($vi.LegalCopyright)
Nome original  : $($vi.OriginalFilename)
Assinatura     : $($sig.Status) - $($sig.SignerCertificate.Subject)
Coletado em    : $((Get-Date).ToString('yyyy-MM-dd HH:mm:ss'))
"@
$summary | Set-Content -Encoding utf8 (Join-Path $out 'summary.txt')
Write-Host $summary

# dumpbin (MSVC) para cabeçalhos PE, dependências e imports.
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$dumpbin = $null
if (Test-Path $vswhere) {
    $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($vs) {
        $dumpbin = Get-ChildItem (Join-Path $vs 'VC\Tools\MSVC') -Recurse -Filter dumpbin.exe -ErrorAction SilentlyContinue |
            Where-Object FullName -match 'Hostx64\\x64' | Select-Object -First 1 -ExpandProperty FullName
    }
}
if (-not $dumpbin) {
    Write-Host 'dumpbin não encontrado (instale Visual C++ Build Tools). Apenas o resumo foi gerado.' -ForegroundColor Yellow
    exit 0
}
& $dumpbin /nologo /headers $Path | Set-Content -Encoding utf8 (Join-Path $out 'headers.txt')
& $dumpbin /nologo /dependents $Path | Set-Content -Encoding utf8 (Join-Path $out 'dependents.txt')
& $dumpbin /nologo /imports $Path | Set-Content -Encoding utf8 (Join-Path $out 'imports.txt')

# Lista plana DLL!função para estudo.
$flat = New-Object System.Collections.Generic.List[string]
$dll = ''
foreach ($line in Get-Content (Join-Path $out 'imports.txt')) {
    if ($line -match '^\s{4}(\S+\.dll)\s*$') { $dll = $Matches[1]; continue }
    if ($dll -and $line -match '^\s+[0-9A-F]+\s+([A-Za-z_][\w@?$]*)\s*$') { $flat.Add("$dll!$($Matches[1])") }
}
$flat | Set-Content -Encoding utf8 (Join-Path $out 'imports_flat.txt')
Write-Host ''
Write-Host "Dependências e $($flat.Count) funções importadas registradas em $out" -ForegroundColor Green
