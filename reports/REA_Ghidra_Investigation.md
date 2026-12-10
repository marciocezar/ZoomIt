# Relatório — investigação com REA e Ghidra

## Objetivo

Instalar o REA e o Ghidra de forma controlada (autorizado pelo usuário em 2026-12-10), analisar estaticamente o `ZoomIt64.exe` em modo de estudo e registrar evidências e hipóteses. Nada aqui foi copiado para o RustZoom.

## Ambiente e versões

| Item | Versão / local | Verificação |
|---|---|---|
| JDK | Eclipse Temurin **25.0.5.1+2**, `C:\Users\cezar\tools\jdk-25.0.5.1+2` | SHA-256 do ZIP `849d380a…c5eb5b` = valor da API Adoptium |
| Ghidra | **12.2** (`Ghidra_12.2_build`), `C:\Users\cezar\tools\ghidra_12.2_PUBLIC` | SHA-256 do ZIP `2c2cd776…a7be67` = valor publicado na release oficial |
| REA | `rea-agents` **7.1.0**, `C:\Users\cezar\tools\rea` | integridade npm `sha512-hUVnKHWF…obBkFg==`; repositório `github.com/morluto/rea` |
| Node.js | v26.13.0 | — |

`make ghidra-check` e `make rea-check` saem com código **0**.

**Correção do plano inicial:** o Ghidra 12.2 exige **JDK 25** (`application.java.min=25`). O JDK 21 chegou a ser baixado e extraído, mas foi removido assim que vi esse requisito.

## Mudanças no host

| Mudança | Reversão |
|---|---|
| Pastas `C:\Users\cezar\tools\{jdk-25.0.5.1+2, ghidra_12.2_PUBLIC, ghidra_user, rea, _downloads}` | Apagar as pastas |
| `mcpServers.rea` acrescentado em `C:\Users\cezar\.claude.json` (diff antes/depois: só essa chave nova) | Remover a chave ou restaurar o backup do setup |
| Skill `C:\Users\cezar\.claude\skills\reverse-engineer-anything` | Apagar a pasta |

Sem variáveis de ambiente globais, sem administrador, sem instalador MSI. Detalhes em [Ghidra.md](../docs/reverse-engineering/Ghidra.md) e [REA.md](../docs/reverse-engineering/REA.md).

## Comandos

```bat
:: JAVA_HOME e JAVA_TOOL_OPTIONS (pastas do Ghidra fora do AppData virtualizado) definidos só no processo
analyzeHeadless.bat <scratchpad>\ghidra_proj ZoomItStudy -import C:\_code\ZoomIt\ZoomIt64.exe -overwrite ^
  -scriptPath scripts\analysis\ghidra -postScript RzSummary.java -analysisTimeoutPerFile 3600
```

- Duração: **281 s**. Resultado: `REPORT: Analysis succeeded`.
- SHA-256 do `ZoomIt64.exe` antes e depois: `df325e3e…d75c0b`, **inalterado**.
- O projeto do Ghidra ficou no scratchpad da sessão, fora do repositório.
- O script [RzSummary.java](../scripts/analysis/ghidra/RzSummary.java) imprime só contagens e nomes. Saída bruta: [reference/ghidra_summary.txt](reference/ghidra_summary.txt).

## Evidências (observadas)

| Medida | Valor |
|---|---|
| Linguagem / compilador | `x86:LE:64:default` / `windows`, base `0x140000000` |
| `.text` | 1 937 408 bytes (código) |
| `.rsrc` | **60 416 000 bytes**: ~88% do arquivo de 68,8 MB são recursos, não código |
| Funções | 4 860 internas + 119 thunks |
| Strings definidas | 3 290 |
| Imports por DLL | USER32 145 · KERNEL32 179 · GDIPLUS 54 · GDI32 42 · OLE32 15 · ADVAPI32 12 · MFPLAT 5 · WINMM 5 · SHELL32 5 · MF 1 · MFREADWRITE 1 · WinRT (api-ms-win-core-winrt*) 6 |

Pontos de uso de APIs de interesse (referências ao ponteiro da IAT; contagem **aproximada**, serve para comparar ordens de grandeza):

| API | Ref. | API | Ref. |
|---|---|---|---|
| `RegisterHotKey` | 120 | `UnregisterHotKey` | 64 |
| `BitBlt` | 56 | `StretchBlt` | 12 |
| `SetTimer` | 36 | `CreateWindowExW` | 28 |
| `CreateFontIndirectW` | 24 | `OpenClipboard` / `SetClipboardData` | 18 / 16 |
| `Shell_NotifyIconW` | 12 | `MonitorFromPoint` | 10 |
| `RegCreateKeyExW` | 10 | `RoGetActivationFactory` | 9 |
| `SetWindowDisplayAffinity` | 8 | `SetWindowsHookExW` | 6 |
| `UpdateLayeredWindow` / `SetLayeredWindowAttributes` | 6 / 6 | `GdipSaveImageToFile` | 6 |
| `MFStartup` | 4 | `PlaySoundW` | 1 |

**Ausentes da tabela de imports estática:** `MagInitialize`, `MagSetFullscreenTransform` e demais `Mag*`; `D3D11CreateDevice`; `CreateDirect3D11DeviceFromDXGIDevice`; `MFCreateSinkWriterFromURL`; `GetCursorInfo`; `DrawIconEx`; `GetDpiForWindow`; `SetThreadDpiAwarenessContext`. Também ausentes: **`WinHttpOpen` e `InternetOpenW`** (nenhuma API HTTP importada).

## Hipóteses (não verificadas por desmontagem)

1. **Magnification e Direct3D são carregados dinamicamente.** Os nomes não estão nos imports, mas as strings `magnification.dll`, `Mag*`, `D3D11CreateDevice` e `CreateDirect3D11DeviceFromDXGIDevice` existem no binário ([Reference_Analysis](Reference_Analysis.md)). Isso é coerente com `LoadLibrary` + `GetProcAddress`. O RustZoom liga `Magnification.dll` estaticamente, o que é mais simples e funciona em todo Windows 10/11.
2. **Captura de gravação via Windows.Graphics.Capture (WinRT).** Apontam para isso `RoGetActivationFactory`, as strings `GraphicsCaptureItem`/`IsCursorCaptureEnabled` e a ausência de `MFCreateSinkWriterFromURL` nos imports (o writer provavelmente é obtido por outra fábrica ou carregado dinamicamente). O RustZoom usa GDI `BitBlt` + SinkWriter, e WGC está no [Roadmap](../docs/Roadmap.md).
3. **O grande número de referências a `RegisterHotKey`/`UnregisterHotKey`** sugere registro por funcionalidade e temporário (ex.: teclas válidas só durante um modo), o mesmo padrão adotado de forma independente pelo RustZoom no Live Zoom (Ctrl+↑/↓/Esc temporários).
4. **`.rsrc` de 60 MB** indica recursos embutidos volumosos (provavelmente mídia ou dados de interface), sem relação com a lógica de zoom.
5. **Sem rede:** nenhuma API HTTP importada. Compatível com um app totalmente local, mesmo princípio do RustZoom.

## Limitações

- Nenhuma função foi descompilada nem lida em pseudo-C. A análise ficou em seções, imports, contagens de referências e strings, por decisão de projeto (regra: não usar engenharia reversa para copiar implementações).
- As contagens de referências são aproximadas (incluem referências indiretas via thunk).
- O servidor MCP do REA só fica disponível depois de reiniciar o Claude Code, por isso ainda **não foi usado** nesta investigação. A análise acima foi feita com o Ghidra headless.

## Próximas ações

1. Reiniciar o Claude Code e usar o MCP `rea` para consultas pontuais, como as referências cruzadas de `RoGetActivationFactory`, para confirmar a hipótese 2, sempre registrando só a sequência de APIs.
2. Usar essas evidências para decidir a migração da gravação para Windows.Graphics.Capture (Roadmap 0.3).
