# Guia do código Rust

Este guia explica **como o código está organizado e por quê**, para quem quer estudar, corrigir ou estender o RustZoom.

## 1. Cargo Workspace

```toml
[workspace]
resolver = "3"
members = ["crates/rustzoom-core", "crates/rustzoom-render", "apps/rustzoom"]
```

- `[workspace.package]` centraliza versão (0.1.0), edição (2024) e licença (MIT). Cada `Cargo.toml` membro usa `version.workspace = true`.
- `[workspace.dependencies]` fixa as versões de terceiros em um só lugar.
- `[profile.release]`: `lto = "thin"`, `codegen-units = 1` e `strip = true`, para um executável pequeno (≈1,3 MB).
- `[profile.dev.package."*"] opt-level = 2`: otimiza as dependências até em debug, porque o pipeline de pixels sem otimização ficaria lento demais para testar interativamente.
- `rust-toolchain.toml`: canal `stable` com rustfmt e clippy.

### Dependências e justificativas

| Crate | Onde | Por quê | Alternativa descartada |
|---|---|---|---|
| `serde` + `toml` | core | Preferências legíveis e editáveis à mão, com valores padrão | JSON (menos amigável); registro do Windows (não portável) |
| `tiny-skia` 0.12 | render | Rasterizador 2D em Rust puro (antialiasing, paths, blend modes), idêntico nas duas plataformas | Direct2D/Core Graphics (duas implementações); wgpu (pesado para 2D simples) |
| `ab_glyph` | render | Lê TTF/OTF e entrega contornos de glifos, desenhados como paths do tiny-skia | DirectWrite/CoreText (dois códigos); fontdue |
| `png` | render | Codificador PNG puro Rust | `image` (traz muitos formatos desnecessários) |
| `windows` 0.62 | app (Windows) | Bindings oficiais da Microsoft para Win32, COM e Media Foundation | `winapi` (sem manutenção); `windows-sys` (sem COM ergonômico) |
| `objc2`, `objc2-app-kit`, `objc2-foundation`, `block2` | app (macOS) | Bindings Objective-C seguros e mantidos; `define_class!` cria subclasses de NSView/NSObject | `cocoa`/`objc` (descontinuados) |
| `embed-resource` (build) | app (Windows) | Compila `.rc` (ícone, manifest, VERSIONINFO) | — |

Não usamos `tray-icon`, `tao`/`winit` nem `wgpu`. A bandeja e as janelas necessárias são poucas e simples, e as APIs nativas dão controle total sobre foco, transparência e exclusão de captura.

## 2. `rustzoom-core`

| Módulo | Tipos principais | Observações |
|---|---|---|
| `geometry` | `Point` (f32), `Rect`, `PixelRect` (i32), `distance_to_segment` | Coordenadas sempre em **pixels físicos**, origem no topo-esquerda |
| `color` | `Color`, `PALETTE[8]`, `parse_color`, `color_for_key` | Cores em RGBA lógico; o render converte para BGRA |
| `zoom` | `ZoomView`, `ZoomAnimation`, `MIN_LEVEL`=1, `MAX_LEVEL`=32 | `source_rect()` devolve o retângulo da origem a ampliar |
| `annotation` | `ShapeKind`, `Stroke`, `TextItem`, `Item`, `Background`, `Canvas` | `Canvas::revision()` muda a cada alteração e serve de chave de cache do render |
| `session` | `Session`, `InputEvent`, `Response`, `Request`, `Mode`, `ToolState` | O coração da interação ([seção 4](#4-a-máquina-de-estados-session)) |
| `timer` | `BreakTimer`, `TimerCommand`, `format_mmss` | Baseado em prazo; nunca "conta" com sleep |
| `hotkey` | `Hotkey`, `HotkeyKey`, `parse`, `display(mac)` | `"Ctrl+Shift+5"` ↔ estrutura; exige ao menos um modificador |
| `settings` | `Settings` e seções, `resolve`, `sanitize`, `load`, `save` | Gravação atômica (arquivo temporário + rename) |
| `actions` | `Action`, `Availability`, `Platform` | O que existe em cada SO; o menu usa isso para desabilitar itens planejados |
| `naming` | `LocalDateTime`, `timestamped_name`, `unique_path` | Nunca sobrescreve: acrescenta `_2`, `_3`… |
| `log` | `init`, `info`, `warn`, `error` | Arquivo `rustzoom.log`, truncado acima de 1 MiB |

## 3. `rustzoom-render`

- `Image { width, height, data: Vec<u8> }` guarda **BGRA** (a ordem nativa de DIBs e de `NSBitmapImageRep` little-endian).
- O tiny-skia trabalha em RGBA pré-multiplicado. Em vez de converter cada quadro, guardamos BGRA **direto** no `Pixmap` e trocamos R↔B só ao criar a cor da tinta (`paint_color`). Como as operações de composição são simétricas entre os canais, o resultado é correto e não há conversão por pixel.
- `Compositor::render(session, with_cursor)` mantém duas camadas:
  - `base`: snapshot ampliado (filtro bilinear, `BlendMode::Source`) + itens confirmados. Fica em cache pela chave (vista, revisão do canvas, fundo).
  - `frame`: cópia da base + traço em andamento + texto em edição + cursor da caneta + escurecimento do recorte.
- `text.rs`: `FontHandle` carrega `.ttf`, `.otf` e `.ttc`. Escala = `size / units_per_em`; altura de linha = 1,25 × size.
- `icon.rs`: o ícone é **desenhado em código** (vetorial), então não há arquivos binários de origem. `examples/make_icons.rs` gera `.ico` e PNGs.

## 4. A máquina de estados `Session`

```text
           Ctrl+1                    clique/tecla de desenho           Esc / botão direito
 (nada) ─────────► Viewing ───────────────────────────────► Drawing ──────────────────► Viewing
                     │  roda/↑↓ = nível                        │ T                          (Zoom)
                     │  Esc/direito = sair                     ▼                             ou sair (Draw)
                     │                                       Typing ── Enter/Esc ──► Drawing
 Ctrl+6 ──────────► Selecting ── arrastar+soltar ──► Request::Region ─► sair
```

- `Mode::Viewing`: só no `SessionKind::Zoom`; o mouse move a vista.
- `Mode::Drawing`: a vista trava. Arrastar cria um `Stroke` cujo `ShapeKind` depende dos modificadores **no momento do clique** (`shape_for`).
- `Mode::Typing(TextItem)`: recebe `InputEvent::Text(char)` já traduzido pelo layout de teclado do SO, o que garante acentos corretos em teclados ABNT2 e internacionais. O campo `swallow_text` descarta o `t` que o SO entrega logo após a tecla T abrir o modo texto (bug encontrado no teste E2E).
- `Mode::Selecting`: recorte; o retângulo é normalizado e limitado à tela.

Toda decisão é testada em `session.rs::tests`, sem nenhuma janela.

## 5. Backend Windows (`apps/rustzoom/src/win`)

| Arquivo | Conteúdo |
|---|---|
| `mod.rs` | `run()`: mutex de instância única, `SetProcessDpiAwarenessContext` (via manifest), janela oculta `RustZoomMain`, bandeja, hotkeys, loop `GetMessageW`. `on_action` despacha cada `Action`. Indicador REC. Menu da bandeja |
| `overlay.rs` | Janela `RustZoomOverlay` (`WS_POPUP`, `WS_EX_TOPMOST \| WS_EX_TOOLWINDOW`) do tamanho do monitor. Traduz `WM_*` → `InputEvent`. Desenha com `SetDIBitsToDevice`. Timers: tick de animação (15 ms, só quando `needs_ticks`) e relógio do temporizador (250 ms) |
| `capture.rs` | `ScreenGrabber` (DIB top-down persistente + `BitBlt` com `CAPTUREBLT`, cursor opcional via `DrawIconEx`) |
| `live_zoom.rs` | `MagInitialize` + `MagSetFullscreenTransform`; suavização do centro |
| `recorder.rs` | Thread de gravação: `MFStartup` → `MFCreateSinkWriterFromURL` → tipo de saída H.264, entrada RGB32 → `WriteSample` em ritmo de fps → `Finalize` |
| `clipboard.rs` | `CF_DIB` (bottom-up, 32 bpp) + formato registrado "PNG" |
| `tray.rs` | `Shell_NotifyIconW` com `NOTIFYICON_VERSION_4`, ícone normal/gravando, balões |
| `hotkeys.rs` | Conversão `Hotkey` ↔ VK, `RegisterHotKey` com `MOD_NOREPEAT` |
| `settings_ui.rs` | Janela de preferências com controles nativos (`msctls_hotkey32`, combos, `ChooseFontW`) |
| `fonts.rs` | Família → arquivo via `HKLM/HKCU\...\Fonts` |
| `util.rs` | Strings wide, pastas conhecidas, `MessageBoxW`, chave Run |

### FFI e `unsafe`

O crate `windows` expõe as funções Win32 como `unsafe fn`. Por convenção, cada bloco `unsafe` é o menor possível e fica dentro de uma função segura que garante as invariantes (handles válidos, buffers do tamanho certo). Recursos são liberados em `Drop`.

## 6. Backend macOS (`apps/rustzoom/src/mac`)

| Arquivo | Conteúdo |
|---|---|
| `mod.rs` | `NSApplication` com política `Accessory` (sem Dock), classe `RZController` (`define_class!`) com `menuAction:`, `overlayTick:` e `timerDeadline:`, `NSStatusItem` + `NSMenu`, alerta de permissões, `SMAppService` |
| `overlay.rs` | `RZOverlayWindow` (aceita foco mesmo sem borda) e `RZOverlayView` (eventos e `drawRect:`), conversão de pontos para pixels (`backingScaleFactor`, eixo Y invertido) |
| `capture.rs` | `SCShareableContent` → `SCContentFilter` → `SCScreenshotManager.captureImageWithFilter`, chamados pelo runtime Objective-C (`msg_send!`), porque o crate de bindings de ScreenCaptureKit não é usado. Fallback `CGDisplayCreateImage` |
| `hotkeys.rs` | FFI Carbon: `InstallEventHandler` + `RegisterEventHotKey` |
| `ffi.rs` | Declarações `extern "C"` de Carbon, CoreGraphics e links de frameworks |
| `clipboard.rs` | `NSPasteboard.generalPasteboard` + `setData:forType:` PNG |

> **Estado**: compila (`cargo check`/`clippy --target aarch64-apple-darwin`) sem erros nem avisos, mas **não foi executado**. Problemas de runtime (seletores, tempos de vida de blocos, permissões) só aparecem em um Mac.

## 7. Tratamento de erros

- O núcleo retorna `Result<_, SettingsError>`/`Result<_, String>`; nada entra em pânico com entrada do usuário.
- Na UI, erros viram notificação (balão da bandeja ou `NSAlert`) e linha no log. O app continua rodando.
- `settings.toml` inválido: o app usa os padrões e avisa, sem sobrescrever o arquivo do usuário.

## 8. Testes

```powershell
cargo test --workspace          # 46 testes no core + 11 no render
.\scripts\test\windows-smoke.ps1 # E2E no Windows (move mouse e teclado)
.\scripts\test\windows-perf.ps1  # medições de desempenho
```

Detalhes em [Testing](../testing/Testing.md).
