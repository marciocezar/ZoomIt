# Guia de evolução

## Adicionar uma nova função global (ex.: DemoType)

1. `crates/rustzoom-core/src/actions.rs`: a variante já existe. Mude `availability()` para `Implemented` na plataforma.
2. `settings.rs`: adicione o campo em `HotkeySettings` (`demo_type`), com padrão em `Default`, `get` e `set`.
3. Backend: trate a ação em `win::on_action` / `mac::on_action`.
4. Menu: aparece sozinho, porque é gerado a partir de `Action::ALL`.
5. Preferências (Windows): adicione a linha em `settings_ui.rs`.
6. Docs: matriz, atalhos, guia do usuário e CHANGELOG.

## Adicionar uma ferramenta de desenho

1. `annotation.rs`: nova `ShapeKind` + `hit()` (para a borracha).
2. `session.rs`: tecla ou modificador em `shape_for`/`drawing_char`, com testes.
3. `render/lib.rs`: desenho em `draw_stroke`.
Nada muda nos backends.

## Portar Live Zoom e gravação para o macOS

- **Live Zoom:**
  - crie um `SCStream` com filtro que **exclui** a janela de overlay (`SCContentFilter(display:excludingWindows:)`), o que evita a recursão;
  - receba `CMSampleBuffer`s em uma fila;
  - publique o `IOSurface` numa `CALayer` com `contentsRect` = região ampliada (escala na GPU, sem copiar pixels).
- **Gravação:** use o mesmo `SCStream` → `AVAssetWriterInput` (H.264, `expectsMediaDataInRealTime`). O indicador REC deve ser uma janela excluída do filtro.

## Reduzir a CPU do zoom estático no Windows

Hoje o snapshot é reescalado por tiny-skia a cada movimento (≈82% de um núcleo a 1080p). Opções:

1. Usar `StretchBlt`/`SetStretchBltMode(HALFTONE)` direto do DIB do snapshot para a janela, e tiny-skia só para as anotações (camada com alfa via `AlphaBlend`).
2. Direct2D com `ID2D1Bitmap` e interpolação de alta qualidade na GPU.

Mantenha o `Compositor` como referência de saída: os testes unitários do render validam o resultado esperado.

## Gravação com Windows Graphics Capture

Substitua `ScreenGrabber` em `recorder.rs` por `GraphicsCaptureItem` (via `IGraphicsCaptureItemInterop::CreateForMonitor`) + `Direct3D11CaptureFramePool`. Passe as texturas D3D11 ao SinkWriter (`MFCreateDXGISurfaceBuffer` + `IMFDXGIDeviceManager`), sem cópia para a CPU.

## Convenções

- Lógica nova vai para `rustzoom-core`, com testes; os backends só traduzem eventos e chamam o SO.
- Nenhum `unwrap()` em caminhos acionados pelo usuário; erros viram notificação e log.
- `make lint` sem avisos; `make fmt` antes de commitar.
