# Fundamentos de engenharia reversa (aplicados ao RustZoom)

## 1. O que é engenharia reversa

Engenharia reversa é estudar um sistema pronto para entender **como ele funciona**, sem acesso ao projeto original. Em software, há dois níveis:

| Nível | O que se olha | Exemplos de ferramenta |
|---|---|---|
| **Estático** | O arquivo, sem executá-lo: cabeçalhos, imports, strings, recursos, código desmontado | `dumpbin`, Ghidra, `strings`, PE-bear |
| **Dinâmico** | O programa em execução: chamadas de API, janelas, arquivos, rede | Process Monitor, Spy++, API Monitor, depuradores |

No RustZoom, a engenharia reversa teve um objetivo estrito: **descobrir quais APIs do Windows resolvem cada problema** (captura, ampliação ao vivo, gravação, atalhos) e confirmar o comportamento documentado.

### Limites adotados

1. O binário `ZoomIt64.exe` não foi modificado, copiado para o projeto, nem executado com privilégios elevados.
2. Nenhum código descompilado, recurso, ícone ou texto do ZoomIt foi copiado.
3. Nada foi feito para contornar licença, assinatura ou proteção.
4. Comportamentos já descritos na documentação pública foram implementados **a partir da especificação**, sem descompilar.

Separação usada nos relatórios:

- **Evidência observada**: fato verificável (ex.: "o PE importa `RegisterHotKey`").
- **Hipótese**: interpretação (ex.: "o Live Zoom usa a Magnification API", deduzido da string `MagSetFullscreenTransform`).
- **Requisito**: o que o RustZoom precisa fazer.
- **Implementação independente**: como o RustZoom faz, escrito do zero.

## 2. O formato PE (Portable Executable)

Executáveis Windows (`.exe`, `.dll`) seguem o formato PE/COFF:

```text
┌──────────────────────┐
│ Cabeçalho DOS "MZ"   │  compatibilidade; aponta para o cabeçalho PE
├──────────────────────┤
│ Assinatura "PE\0\0"  │
│ COFF File Header     │  máquina (8664 = x64), nº de seções, timestamp, flags
│ Optional Header      │  entry point, subsistema (2 = GUI), versões mínimas de SO,
│                      │  DllCharacteristics (ASLR, NX, CFG...), Data Directories
├──────────────────────┤
│ Tabela de seções     │  .text (código) .rdata (constantes, imports) .data .pdata
│                      │  .rsrc (recursos) .reloc
└──────────────────────┘
```

Campos úteis encontrados no `ZoomIt64.exe` (ver [Reference_Analysis](../../reports/Reference_Analysis.md)):

- `machine 8664`: x64.
- `subsystem 2`: aplicativo GUI (sem console).
- `DllCharacteristics`: High Entropy VA, Dynamic Base (ASLR), NX Compatible, Control Flow Guard. São mitigações de segurança modernas.
- `.rsrc` muito grande (≈60 MB): recursos embutidos. Os nomes não foram extraídos nem reutilizados.

## 3. Imports

A **Import Address Table** lista as DLLs e funções que o programa chama diretamente. É o mapa mais rápido de "o que o programa sabe fazer":

| Import | O que revela |
|---|---|
| `USER32!RegisterHotKey` | Atalhos globais pela API oficial (sem hook) |
| `USER32!SetWindowDisplayAffinity` | Janelas excluídas da captura (ex.: indicadores) |
| `SHELL32!Shell_NotifyIconW` | Ícone na bandeja |
| `GDI32!BitBlt`, `StretchBlt`, `CreateDIBSection` | Captura e escala por GDI |
| `gdiplus!Gdip*` | Desenho antialiased e PNG por GDI+ |
| `MFPlat`, `MFReadWrite` | Gravação de vídeo por Media Foundation |
| `USER32!SetWindowsHookExW` | Algum hook de entrada (provavelmente local/temporário). O RustZoom optou por **não** usar hooks |

Alguns recursos são carregados **dinamicamente** (`LoadLibrary` + `GetProcAddress`) e não aparecem na tabela de imports, só como strings: `magnification.dll`, `MagSetFullscreenTransform`, `Windows.Graphics.Capture`, `Windows.Media.Ocr`.

## 4. Recursos

A seção `.rsrc` guarda ícones, cursores, diálogos, strings, manifest e `VERSIONINFO`. Do ZoomIt foram lidos **apenas** os campos públicos de versão (produto, versão, copyright), que o Explorer também mostra. O RustZoom tem recursos próprios: `apps/rustzoom/resources/rustzoom.rc` e o ícone gerado em código.

## 5. Assinatura Authenticode

`Get-AuthenticodeSignature` confirmou assinatura **válida** da Microsoft Corporation. Isso garante que o arquivo analisado é o original, e foi registrado com o hash SHA-256.

## 6. Ferramentas

- [Ghidra](Ghidra.md): desmontador/descompilador da NSA (Java). Útil para entender fluxos internos. Instalado (12.2 + JDK 25) e usado só para estatísticas de seções, imports e referências: ver [REA_Ghidra_Investigation](../../reports/REA_Ghidra_Investigation.md).
- [REA](REA.md): agentes de IA que orquestram ferramentas de engenharia reversa (inclusive Ghidra via MCP). **Não instalado**, aguardando autorização.
- `dumpbin` (MSVC): usado para headers, dependências e imports. É reproduzível com `make reference-info`.

## 7. Como reproduzir

```powershell
make reference-info   # usa ./ZoomIt64.exe; outro local: ZOOMIT=<caminho>
# resultados em reports/reference/: summary.txt, headers.txt, dependents.txt, imports.txt, imports_flat.txt
```
