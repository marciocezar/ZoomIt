# Arquitetura de software — RustZoom 0.1.0

## 1. Contexto

O RustZoom é um utilitário pessoal para apresentações técnicas. Ele amplia a tela, desenha sobre ela, captura imagens, grava vídeo e mostra um temporizador. Roda em segundo plano, na bandeja do Windows ou na barra de menus do macOS, e é acionado por atalhos globais.

É uma **implementação independente** inspirada no comportamento documentado do Sysinternals ZoomIt. Nenhum código, recurso ou ícone do ZoomIt foi copiado. A análise do executável de referência se limitou a metadados públicos (imports, versão, assinatura) para entender quais APIs do sistema resolvem cada problema ([Reference_Analysis](../../reports/Reference_Analysis.md)).

Diagrama C1: [`c1-contexto`](../../diagrams/png/01-c1-contexto.png).

## 2. Objetivos e requisitos de qualidade

| Objetivo | Como é atendido |
|---|---|
| Leve em repouso | Nenhuma thread de trabalho ociosa: o thread de UI bloqueia em `GetMessageW` ou no run loop do AppKit. Medido: 0 ms de CPU em 10 s, 4 MB de memória privada |
| Ativação rápida | Captura GDI do monitor (≈10 ms) e overlay pré-registrado. Medido: ≈47 ms do atalho até a janela visível |
| Nativo, sem web | Win32/COM e AppKit/ScreenCaptureKit; sem Electron/WebView. Executável de 1,3 MB |
| Código compartilhado | Toda a lógica de interação, zoom, anotação, temporizador, preferências e renderização fica em crates sem dependência de SO |
| Privacidade | Sem rede, sem telemetria; gravação só por ação explícita, com indicador visível |
| Sem privilégios | Executa `asInvoker`; tudo é por usuário (HKCU, %APPDATA%, ~/Library) |

Requisitos completos: [Requirements](../requirements/Requirements.md).

## 3. Visão geral

```text
┌──────────────────────────── apps/rustzoom (binário) ─────────────────────────────┐
│  main.rs ──► win::run()  (cfg windows)        ──► mac::run()  (cfg macos)          │
│  win/: tray, hotkeys, overlay, capture,          mac/: status item, hotkeys Carbon,│
│        live_zoom, recorder, clipboard,                 overlay NSWindow, capture   │
│        settings_ui, fonts, util                        SCK, clipboard               │
└───────────────┬──────────────────────────────────────────────┬────────────────────┘
                │ InputEvent / Response / Request               │ Image BGRA
┌───────────────▼───────────────┐              ┌────────────────▼───────────────────┐
│ crates/rustzoom-core          │              │ crates/rustzoom-render              │
│ geometry · color · zoom       │◄─────────────│ Compositor (tiny-skia)              │
│ annotation (Canvas, undo)     │   lê estado  │ text (ab_glyph) · icon · PNG        │
│ session (máquina de estados)  │              │ render_timer                        │
│ timer · hotkey · settings     │              └────────────────────────────────────┘
│ actions · naming · log        │
└───────────────────────────────┘
```

Diagramas: [C2 containers](../../diagrams/png/02-c2-containers.png), [C3 componentes](../../diagrams/png/03-c3-componentes.png), [arquitetura Rust](../../diagrams/png/04-arquitetura-rust.png).

### 3.1 Por que três crates (e não sete)

O prompt original sugeria `rustzoom-capture`, `-hotkeys`, `-settings`, `-platform` etc. Pelo princípio KISS, o código foi agrupado pela **dependência de SO**:

- `rustzoom-core`: lógica pura, testável em qualquer host. Depende de serde e toml.
- `rustzoom-render`: pixels. Depende de tiny-skia, ab_glyph e png; também é portável e testável.
- `rustzoom` (app): tudo que toca o SO, em `win/` e `mac/`, separados por `#[cfg]`.

Captura, hotkeys e clipboard são finos demais em cada plataforma para justificar um crate próprio. Separá-los criaria traits sem uma segunda implementação útil.

## 4. Componentes

| Componente | Arquivo | Responsabilidade |
|---|---|---|
| `Session` | `core/session.rs` | Máquina de estados de uma sessão de overlay (Zoom, Draw, Snip). Recebe `InputEvent`, devolve `Response { redraw, exit, request }` |
| `ZoomView` / `ZoomAnimation` | `core/zoom.rs` | Mapeia o cursor para a região de origem. A fórmula `origem = cursor·(1−1/nível)`, limitada às bordas, mantém o ponto sob o cursor fixo |
| `Canvas` | `core/annotation.rs` | Lista de itens (traços, formas, textos) + histórico de operações (`Added`, `Removed`, `Cleared`) para desfazer qualquer ação, inclusive "limpar" |
| `BreakTimer` | `core/timer.rs` | Contagem por prazo (`Instant`), pausa, ajuste e teclas |
| `Settings` | `core/settings.rs` | Preferências TOML, valores padrão, saneamento e detecção de conflitos de atalho |
| `Action` | `core/actions.rs` | Catálogo das funções globais e disponibilidade por plataforma (implementado/planejado) |
| `Compositor` | `render/lib.rs` | Compõe snapshot ampliado + anotações + UI (cursor da caneta, seleção) em um quadro BGRA |
| Backend Windows | `apps/rustzoom/src/win/` | Bandeja, hotkeys, overlay, captura GDI, Magnification, Media Foundation, clipboard, preferências |
| Backend macOS | `apps/rustzoom/src/mac/` | NSStatusItem, Carbon hotkeys, NSWindow overlay, ScreenCaptureKit, NSPasteboard |

## 5. Interfaces entre núcleo e plataforma

O contrato é deliberadamente **de dados, não de traits**:

```rust
// plataforma → núcleo
enum InputEvent { MouseMove{pos,mods}, MouseDown{pos,button,mods}, MouseUp{..},
                  Wheel{pos,notches,mods}, KeyDown{key,mods}, KeyUp{..}, Text(char), Tick(Instant) }
// núcleo → plataforma
struct Response { redraw: bool, exit: bool, request: Option<Request> }
// o cursor desejado é consultado com Session::cursor_style()
enum Request { CopyFrame, SaveFrame, Region { rect, purpose } }
```

Cada backend só traduz eventos nativos (`WM_*` / `NSEvent`) para `InputEvent` em **pixels físicos com origem no topo**. Depois executa os `Request`s: clipboard, arquivo ou gravação. Isso permite testar toda a interação com testes unitários, sem janelas.

## 6. Threading

| Thread | Plataforma | Função |
|---|---|---|
| UI (principal) | ambas | Loop de mensagens, hotkeys, overlay, render, timers do SO |
| `rustzoom-recorder` | Windows | Captura GDI + `IMFSinkWriter`. Sinal de parada por `AtomicBool`; ao terminar, avisa a UI por `PostMessageW(WM_APP+2)` |
| callback SCK | macOS | `SCScreenshotManager` responde em fila própria; o thread principal espera por canal com timeout de 3 s |

Estado global por `thread_local! { RefCell<Option<App>> }`, acessado com `try_borrow_mut`. Isso evita pânico de reentrância quando uma chamada Win32 (ex.: `MessageBox`) bombeia mensagens durante um empréstimo. Ações que precisam rodar fora do empréstimo vão para a fila `After` do overlay.

Diagrama: [threading](../../diagrams/png/13-threading.png).

## 7. Gerenciamento de recursos

- Handles Win32 (HDC, HBITMAP, HICON) são liberados por `Drop` (`ScreenGrabber`, `Tray`).
- O overlay é destruído ao sair do modo, junto com o snapshot e os buffers (cerca de 30 MB a 1080p).
- A gravação para e espera a thread (`stop_and_wait`) ao encerrar o app, para o MP4 ser finalizado.
- `MagUninitialize` é chamado no encerramento se o Live Zoom foi usado.
- Instância única via mutex nomeado `Local\dev.rustzoom.RustZoom.SingleInstance`.

## 8. Segurança e privacidade

- Nenhuma conexão de rede: não há crate HTTP nem dependência de rede.
- Nenhum hook global de teclado/mouse (`SetWindowsHookEx` não é usado). Hotkeys usam APIs registradas do SO.
- O overlay é uma janela própria; o conteúdo de outros apps nunca é modificado.
- Gravação: só por atalho ou menu; indicador REC visível + ícone vermelho na bandeja.
- macOS: permissão de Gravação de Tela pedida só ao usar uma função de captura; nenhuma tentativa de contornar o TCC.

## 9. Performance

Medições em [Performance_Report](../../reports/Performance_Report.md). Pontos de projeto:

- O renderizador mantém em cache a camada base (snapshot ampliado + anotações confirmadas), recalculada só quando a vista, a revisão do canvas ou o fundo mudam. Traços em andamento e o cursor são desenhados por cima.
- Live Zoom delega a ampliação ao DWM (Magnification API): o app só atualiza o centro a cada `live_refresh_ms`.
- Temporizador oculto: um único `SetTimer` ou `NSTimer` no prazo final, sem polling.

## 10. Portabilidade

| Item | Windows | macOS |
|---|---|---|
| Captura | GDI `BitBlt` + CAPTUREBLT | `SCScreenshotManager` (14+) → fallback `CGDisplayCreateImage` |
| Overlay | `WS_POPUP` TOPMOST + `SetDIBitsToDevice` | `NSWindow` sem borda, nível screen-saver + `NSBitmapImageRep` |
| Hotkeys | `RegisterHotKey` | Carbon `RegisterEventHotKey` |
| Clipboard | `CF_DIB` + "PNG" | `NSPasteboardTypePNG` |
| Bandeja/menu | `Shell_NotifyIconW` | `NSStatusItem` |
| Autostart | HKCU Run | `SMAppService.mainApp` |
| DPI | manifest PerMonitorV2; pixels físicos | `backingScaleFactor`; pontos → pixels |

## 11. Trade-offs registrados

1. **Renderização em CPU (tiny-skia)** em vez de GPU (wgpu/D2D): menos dependências, mesmo código nas duas plataformas e saída determinística testável. Custo: cerca de 82% de um núcleo durante o pan a 1080p. Próximo passo possível: escala por `StretchBlt` ou Core Animation, mantendo tiny-skia só nas anotações.
2. **GDI em vez de Windows Graphics Capture** para snapshot e gravação: API síncrona simples, sem WinRT nem D3D. WGC entra no roadmap para reduzir CPU na gravação.
3. **Magnification API** no Live Zoom: zero cópia e sem captura recursiva. Limitação: amplia a área de trabalho inteira e pede foco do DWM.
4. **Preferências no macOS via TOML/TextEdit**: evita escrever uma janela AppKit complexa sem poder testá-la em um Mac real.

## 12. Evolução

Ver [Roadmap](../Roadmap.md) e [Guia de evolução](../development/Evolution_Guide.md).
