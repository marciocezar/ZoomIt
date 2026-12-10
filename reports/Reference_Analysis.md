# Relatório — análise do executável de referência

## Objetivo

Registrar fatos verificáveis sobre o `ZoomIt64.exe` para orientar a escolha de APIs do RustZoom, sem executar, modificar ou copiar o binário.

## Ambiente

Windows 11 Education 10.0.26300 (AMD64), PowerShell 5.1, MSVC 14.51 (`dumpbin`), Python 3.15 (busca de strings somente leitura).

## Ferramentas e comandos

```powershell
make reference-info   # usa ./ZoomIt64.exe; outro local: ZOOMIT=<caminho>
# = Get-FileHash, VersionInfo, Get-AuthenticodeSignature, dumpbin /headers /dependents /imports
```

A busca de strings (ASCII e UTF-16LE) foi feita por um script Python de leitura que conta ocorrências de termos específicos.

## Evidências

### Identificação

| Campo | Valor |
|---|---|
| Caminho | `C:\_code\ZoomIt\ZoomIt64.exe`, na raiz do repositório, ao lado do código do RustZoom (não movido, não modificado) |
| Tamanho | 68 774 240 bytes |
| SHA-256 | `DF325E3EAEDFC33A0C51BA217F93A39E8D70CA2587466208004E5ED0C3D75C0B` |
| Produto / descrição | Sysinternals ZoomIt / Sysinternals Screen Magnifier |
| Versão | 12.31 |
| Nome original | ZoomIt.exe |
| Assinatura | **Valid**: CN=Microsoft Corporation |

### Cabeçalho PE (`reports/reference/headers.txt`)

| Campo | Valor |
|---|---|
| Máquina | 8664 (x64) |
| Timestamp | 6AEB840E (2026-11-04) |
| Subsistema | 2 (Windows GUI), versão 6.00 |
| Entry point | 0x1401774A0 |
| Size of image | 0x4265000 |
| DLL characteristics | High Entropy VA, Dynamic base (ASLR), NX, Control Flow Guard, Terminal Server Aware |
| `.rsrc` | 0x399E000 bytes (≈57,6 MiB) |

### Dependências e imports (`dependents.txt`, `imports_flat.txt`)

494 funções importadas em 25 módulos. Por DLL: KERNEL32 179, USER32 145, gdiplus 54, GDI32 42, ole32 15, ADVAPI32 12, WINMM 5, SHELL32 5, MFPlat 5, UxTheme 4, VERSION 3, WTSAPI32 2, COMDLG32 2, MSIMG32 1, MFReadWrite 1, MF 1, SHLWAPI 1, além de `api-ms-win-core-winrt*` e `api-ms-win-core-synch*`.

Imports relevantes: `RegisterHotKey`, `UnregisterHotKey`, `SetWindowDisplayAffinity`, `SetWindowsHookExW`, `Shell_NotifyIconW`, `BitBlt`, `StretchBlt`, `CreateDIBSection`, `AlphaBlend`, `UpdateLayeredWindow`, `Gdip*`, `ChooseFontW`, `PlaySoundW`, `RegSetValueExW`, `CreateMutexExW`, `WTSRegisterSessionNotification`, funções de clipboard, `RegisterClipboardFormatW`, `MFStartup`, `MFCreateMediaType`, `MFCreateSourceReaderFromMediaSource`, `RoGetActivationFactory`.

### Strings (contagem de ocorrências, sem extração de conteúdo)

| Termo | ASCII | UTF-16 |
|---|---|---|
| `magnification.dll` | 0 | 1 |
| `MagInitialize` / `MagSetWindowTransform` / `MagSetFullscreenTransform` | 1 / 1 / 1 | 0 |
| `Windows.Graphics.Capture` | 1 | 4 |
| `GraphicsCaptureItem` | 24 | 1 |
| `IsCursorCaptureEnabled` / `IsBorderRequired` | 0 | 1 / 1 |
| `D3D11CreateDevice` / `CreateDirect3D11DeviceFromDXGIDevice` | 1 / 1 | 0 |
| `Windows.Media.Ocr` | 1 | 1 |
| `Software\Sysinternals\ZoomIt` | 0 | 2 |

## Interpretação (hipóteses)

| Hipótese | Base | Decisão no RustZoom |
|---|---|---|
| Live Zoom usa a Magnification API carregada dinamicamente | `magnification.dll` + `Mag*` como strings, não como imports | **Adotado** (`MagSetFullscreenTransform`) |
| Captura moderna via Windows Graphics Capture + D3D11 | `GraphicsCaptureItem`, `IsCursorCaptureEnabled`, `D3D11CreateDevice` | Roadmap; a 0.1.0 usa GDI por simplicidade |
| Gravação com Media Foundation | MFPlat, MFReadWrite, MF | **Adotado** (`IMFSinkWriter`) |
| Janelas excluídas da captura | `SetWindowDisplayAffinity` | **Adotado** no indicador REC |
| Atalhos por registro, não por hook | `RegisterHotKey` | **Adotado**; hooks não usados |
| Preferências no registro | `Software\Sysinternals\ZoomIt` + `RegSetValueExW` | Não adotado: o RustZoom usa TOML por portabilidade |
| OCR via WinRT | `Windows.Media.Ocr` | Roadmap |

## Resultados

As APIs necessárias para cada funcionalidade foram identificadas e confirmadas pela documentação pública da Microsoft. A implementação do RustZoom foi escrita do zero.

## Limitações

- Nenhuma análise dinâmica: o binário não foi executado.
- Nenhuma desmontagem ou descompilação (Ghidra ausente; ver [REA_Ghidra_Investigation](REA_Ghidra_Investigation.md)).
- Os recursos `.rsrc` não foram inspecionados além do `VERSIONINFO`.

## Próximas ações

- Opcional, com autorização: observar o ZoomIt em execução (sem privilégios elevados) para comparar a latência de ativação com a do RustZoom pelo mesmo método de `windows-perf.ps1`.
