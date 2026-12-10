# Relatório — release 0.1.0

## Objetivo

Registrar os artefatos da versão 0.1.0, como foram gerados e como verificá-los.

## Ambiente

Windows 11 Education 10.0.26300 · rustc 1.99.1 · MSVC 14.51 · GNU Make 4.4.1. Data: 2026-12-10 11:40; reempacotado às 15:23 depois de mover o projeto para `C:\_code\ZoomIt`.

## Comando

```powershell
make release   # fmt-check → lint (-D warnings) → test → package-windows → checksums
```

Resultado: **código 0**. rustfmt sem diferenças, clippy sem avisos, 57/57 testes passando, pacote e checksums gerados.

## Artefatos

| Arquivo | Tamanho | SHA-256 |
|---|---|---|
| `dist/RustZoom-0.1.0-windows-x86_64.zip` | 627 850 bytes | `cf48863a3f2d13c29b52218dc19f10d75a24fac0f60d84f816bdf5569dd2ff78` |
| `rustzoom.exe` (dentro do ZIP) | 1 329 664 bytes | `5180268af7859689eae5aad34dff660b2119b0ba9955f194430d22bd7297852a` |

O SHA-256 do `rustzoom.exe` foi o mesmo em dois builds consecutivos na pasta antiga (11:17 e 11:40). Depois da mudança de pasta ele mudou (antes `2fd751f1…20bd`), porque o binário guarda caminhos do diretório de build: o build é reprodutível só para o mesmo caminho. O ZIP muda a cada empacotamento, porque grava as datas dos arquivos.

Verificação:

```powershell
Get-FileHash dist\RustZoom-0.1.0-windows-x86_64.zip -Algorithm SHA256
```

## macOS

**Nenhum artefato macOS foi gerado** (requer um Mac: `make package-macos`). Ver [macOS_Build_Report](macOS_Build_Report.md).

## Estado das funcionalidades na release

Ver [ZoomIt_Feature_Matrix](../docs/analysis/ZoomIt_Feature_Matrix.md). Resumo: Windows com todas as funções prioritárias implementadas e testadas; macOS implementado parcialmente (compila, não testado); DemoType, panorama, OCR e GIF planejados.

## Limitações

- Executável sem assinatura Authenticode.
- Sem artefato macOS.
- Os artefatos ficam em `dist/` (ignorado pelo git) e não foram publicados em lugar nenhum.

## Próximas ações

Gerar `RustZoom-0.1.0-macos-arm64.zip/.dmg` em um Mac, acrescentar ao `SHA256SUMS.txt` e atualizar este relatório.
