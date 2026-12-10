# Relatório — build Windows

## Objetivo

Registrar como o RustZoom 0.1.0 é compilado, verificado e empacotado no Windows x86_64.

## Ambiente

| Item | Versão |
|---|---|
| SO | Windows 11 Education 10.0.26300, AMD64 (8 processadores lógicos) |
| Rust | rustc 1.99.1 / cargo 1.99.1 (stable-x86_64-pc-windows-msvc), rustup 1.29.3 |
| Linker/SDK | Visual Studio 18 Community, MSVC 14.51.36231, Windows SDK 10.0.26100.0 |
| Make | GNU Make 4.4.1 (Chocolatey, 32-bit) |
| Targets instalados | x86_64-pc-windows-msvc, aarch64-apple-darwin (adicionado neste projeto para o type-check; reversível) |

## Comandos e resultados (2026-12-10)

| Comando | Resultado |
|---|---|
| `make doctor` | "Ambiente pronto" (código 0); opcionais ausentes: cmake, Ghidra, REA |
| `make fmt-check` | OK |
| `make lint` (`clippy --workspace --all-targets -D warnings`) | OK, 0 avisos |
| `make test` | OK: 46 + 11 testes |
| `make check-macos` | OK (ver [macOS_Build_Report](macOS_Build_Report.md)) |
| `make package-windows` | OK → `dist/RustZoom-0.1.0-windows-x86_64.zip` |
| `make checksums` | OK → `dist/SHA256SUMS.txt` |
| `make reference-info` | OK → `reports/reference/*` (494 imports) |
| `make build-macos` (no Windows) | Falha intencional: "Este alvo exige um Mac (macOS)" |

## Artefato

| Item | Valor |
|---|---|
| `rustzoom.exe` | 1 329 664 bytes (release: LTO thin, codegen-units 1, strip) |
| Crates no grafo (Windows, dependências normais) | 55 |
| Recursos embutidos | ícone, manifest (`asInvoker`, PerMonitorV2, Common Controls v6), VERSIONINFO 0.1.0 |
| Pacote ZIP | ≈613 KB (exe + install.ps1 + uninstall.ps1 + README.txt + LICENSE.txt) |

## Instalador

Testado em pasta isolada (`-InstallDir <scratch> -NoStartMenu -NoRegister`, para não alterar o host): cópia dos 4 arquivos OK (código 0); desinstalação removeu os arquivos e a pasta (código 0). As opções de atalho no Menu Iniciar, registro em Aplicativos e autostart **não** foram exercitadas neste host, para evitar mudanças desnecessárias.

## Problemas encontrados e corrigidos

| Problema | Correção |
|---|---|
| APIs movidas no crate `windows` 0.62 (`GlobalFree`, `Error::from_thread`, `COLOR_BTNFACE`) | Caminhos e features ajustados (`Win32_Security` para `CreateMutexW`) |
| Make 32-bit abria o PowerShell em WOW64; `ProgramFiles` apontava para `(x86)` e o dumpbin não era encontrado | O Makefile usa `Sysnative\...\powershell.exe` quando `PROCESSOR_ARCHITEW6432` existe |
| `vswhere -latest` sem filtro retornava o SSMS | `-requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64` |
| Scripts `.ps1` sem BOM exibiam acentos errados no PowerShell 5.1 | Todos os `.ps1` gravados em UTF-8 com BOM |

## Limitações

Sem assinatura Authenticode (uso pessoal). O SmartScreen pode avisar ao executar um exe baixado de outra máquina.

## Próximas ações

Opcional: assinar com certificado de código; instalador MSIX ou Inno Setup, se a distribuição crescer.
