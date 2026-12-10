# Relatório — testes Windows

## Objetivo

Verificar o RustZoom 0.1.0 no host Windows atual, com evidências.

## Ambiente

Windows 11 Education 10.0.26300, 1 monitor 1920×1080 (escala 100%), GPUs NVIDIA T500 + Intel Iris Xe. Build release de `target/release/rustzoom.exe`.

## Ferramentas

`cargo test`, `scripts/test/windows-smoke.ps1` (SendInput + captura de tela + clipboard), `scripts/test/windows-perf.ps1`, `apps/rustzoom/examples/mp4_frame.rs` (Media Foundation SourceReader).

## Resultados

### Unitários

| Crate | Testes | Resultado |
|---|---|---|
| rustzoom-core | 46 | ✅ todos passam |
| rustzoom-render | 11 | ✅ todos passam (inclui texto com Segoe UI real) |

### E2E (`smoke_results.json`): 17/17 OK

| # | Verificação | Resultado | Detalhe |
|---|---|---|---|
| 1 | Zoom: overlay aparece (Ctrl+1) | ✅ | ≈245 ms incluindo ≈160 ms da simulação de tecla do script |
| 2 | Desenho: overlay continua ativo | ✅ | |
| 3 | Ctrl+C copia imagem | ✅ | 1920×1080 no clipboard |
| 4 | Ctrl+S salva PNG | ✅ | em `Pictures\RustZoom` (OneDrive) |
| 5 | Esc encerra o zoom | ✅ | |
| 6 | Desenhar sem zoom (Ctrl+2) | ✅ | |
| 7 | Esc encerra o desenho | ✅ | |
| 8 | Recorte copia região 400×200 | ✅ | dimensão exata |
| 9 | Recorte fecha o overlay | ✅ | |
| 10 | Temporizador abre (Ctrl+3) | ✅ | |
| 11 | Temporizador oculta com H | ✅ | |
| 12 | Ctrl+3 reabre o temporizador | ✅ | |
| 13 | Esc cancela o temporizador | ✅ | |
| 14 | Live Zoom liga/desliga sem erro | ✅ | |
| 15 | Indicador de gravação visível | ✅ | |
| 16 | Gravação gera MP4 | ✅ | 2995 KB |
| 17 | Processo continua vivo | ✅ | |

A primeira execução do script teve falsos negativos: o PowerShell converte `$null` em `""` ao chamar `FindWindow`. O script foi corrigido (`[NullString]::Value`) e reexecutado.

### Verificação visual das evidências (`evidence/windows/`)

> As capturas PNG ficam só na máquina local e **não são versionadas**, porque mostram a área de trabalho do desenvolvedor (outras janelas e sessões). Para gerá-las de novo: `make smoke-windows`.

| Arquivo | Conferido |
|---|---|
| `01_zoom_2x.png`, `02_zoom_2_5x_pan.png` | Ampliação nítida e deslocamento correto |
| `03_draw_shapes_text.png` | Caneta, linha, retângulo, elipse, seta, marca-texto e texto "RustZoom: texto ção" com acentos corretos |
| `04_after_undo.png` | Último item removido |
| `05_whiteboard.png`, `06_blackboard.png` | Fundos com anotações preservadas |
| `07_draw_nozoom.png` | Desenho a 1× |
| `08_timer.png`, `09_timer_paused.png` | Contagem e estado pausado |
| `10_live_zoom_gdi.png` | Captura GDI já mostra o conteúdo ampliado ao vivo |
| `11_recording_frame.png` | Quadro do MP4 em 2 s: 1920×1080, orientação e cores corretas, cursor presente, indicador REC **ausente** (exclusão de captura funcionando) |

### Bug encontrado e corrigido pelos testes

A tecla **T** inseria um "t" no início do texto (o `WM_CHAR` da própria tecla). Foi corrigido em `Session` (`swallow_text`), com teste de regressão.

### Itens da lista do prompt

| Item | Estado |
|---|---|
| Inicialização, system tray, menu | ✅ (inicialização medida; menu verificado manualmente durante o desenvolvimento, não pelo script) |
| Hotkeys | ✅ |
| Zoom, movimento, overlay | ✅ |
| Desenho, texto | ✅ |
| Temporizador | ✅ |
| Capturas, clipboard | ✅ |
| Gravação | ✅ |
| Configurações | 🟡 persistência coberta por testes unitários; a janela de Preferências foi aberta durante o desenvolvimento, mas não há teste automatizado da interação |
| Fechamento | ✅ WM_CLOSE → saída 0 em 30 ms, sem órfãos |
| Reinicialização | ✅ nova instância iniciada após o encerramento (script de performance) |

## Limitações

- Um único monitor, a 100% de escala: **multi-monitor e DPI diferente não foram testados** neste host.
- Nenhuma comparação lado a lado com o ZoomIt em execução (o binário de referência não foi executado).
- Sem teste automatizado de duplo clique na bandeja ou do diálogo de fonte.

## Próximas ações

Testar com monitor externo e escala 125–150%; adicionar teste de UI das Preferências.
