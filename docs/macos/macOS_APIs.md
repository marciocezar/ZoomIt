# APIs do macOS usadas pelo RustZoom

> **Estado de validação:** o backend macOS foi escrito e **compila** para `aarch64-apple-darwin` (`make check-macos`, sem erros nem avisos de clippy). **Não foi executado em um Mac.** Tudo abaixo descreve o código, não um comportamento observado. Ver [macOS_Test_Report](../../reports/macOS_Test_Report.md).

Bindings: `objc2` 0.6, `objc2-foundation` 0.3, `objc2-app-kit` 0.3, `block2` 0.6, além de FFI `extern "C"` própria para Carbon, CoreGraphics e links de frameworks (`mac/ffi.rs`).

| Área | API | Arquivo | Notas |
|---|---|---|---|
| App de barra de menus | `NSApplication.sharedApplication`, `setActivationPolicy(.accessory)` | `mod.rs` | Sem ícone no Dock; no bundle, `LSUIElement = true` |
| Delegate/controlador | `define_class!` → `RZController: NSObject` com `menuAction:`, `overlayTick:`, `timerDeadline:`, `applicationWillTerminate:` | `mod.rs` | Alvo dos itens de menu e dos `NSTimer`s |
| Ícone na barra | `NSStatusBar.systemStatusBar.statusItemWithLength(NSVariableStatusItemLength)`, `NSImage(data:)` com `setTemplate(true)` | `mod.rs` | Ícone template 44 px (22 pt @2x), gerado em código |
| Menu | `NSMenu`, `NSMenuItem(title:action:keyEquivalent:)`, `setTag`, `setEnabled`, `setState` | `mod.rs` | Itens planejados aparecem desabilitados |
| Atalhos globais | Carbon `GetApplicationEventTarget`, `InstallEventHandler(kEventClassKeyboard/kEventHotKeyPressed)`, `RegisterEventHotKey`, `UnregisterEventHotKey` | `hotkeys.rs`, `ffi.rs` | **Não** exige Acessibilidade nem Monitoramento de Entrada. `eventHotKeyExistsErr` = conflito |
| Captura (principal) | `SCShareableContent.getShareableContentWithCompletionHandler`, `SCContentFilter(display:excludingWindows:)`, `SCStreamConfiguration`, `SCScreenshotManager.captureImageWithFilter:configuration:completionHandler:` | `capture.rs` | macOS 14+. Chamado pelo runtime Objective-C (`AnyClass::get` + `msg_send!`) com blocos `block2` e espera por canal (timeout de 3 s) |
| Captura (fallback) | `CGDisplayCreateImage` | `capture.rs` | Descontinuada, usada se SCK falhar ou não existir |
| Permissão | `CGPreflightScreenCaptureAccess`, `CGRequestScreenCaptureAccess` | `capture.rs` | Consulta/solicita sem contornar o TCC |
| Pixels | `CGImage` → `NSBitmapImageRep` BGRA (`AlphaFirst \| ThirtyTwoBitLittleEndian`) | `capture.rs` | Mesmo layout BGRA do Windows |
| Tela sob o cursor | `NSEvent.mouseLocation`, `NSScreen.screens`, `frame`, `backingScaleFactor`, `deviceDescription["NSScreenNumber"]` | `capture.rs` | Converte pontos → pixels |
| Overlay | `RZOverlayWindow: NSWindow` (`canBecomeKeyWindow` = YES), estilo borderless, nível 1000 (`NSScreenSaverWindowLevel`), `collectionBehavior` canJoinAllSpaces + fullScreenAuxiliary | `overlay.rs` | Fica acima de apps em tela cheia |
| View | `RZOverlayView: NSView` com `drawRect:`, `acceptsFirstResponder`, `mouseDown/Dragged/Moved/Up:`, `rightMouseDown:`, `scrollWheel:`, `keyDown/Up:` | `overlay.rs` | Converte `NSEvent` → `InputEvent` |
| Animação | `NSTimer.scheduledTimerWithTimeInterval:target:selector:userInfo:repeats:` | `overlay.rs`, `mod.rs` | Só enquanto necessário |
| Clipboard | `NSPasteboard.generalPasteboard`, `clearContents`, `setData:forType:(NSPasteboardTypePNG)` | `clipboard.rs` | |
| Som | `NSSound(named: "Glass")` | `mod.rs` | Fim do temporizador |
| Alertas | `NSAlert` | `mod.rs` | Erros, Sobre, Permissões |
| Login | `SMAppService.mainAppService`, `registerAndReturnError:`, `unregisterAndReturnError:`, `status` | `mod.rs` | macOS 13+; só funciona com o app empacotado como `.app` |
| Abrir arquivos | `/usr/bin/open -e settings.toml`, `open <pasta>`, `open x-apple.systempreferences:...Privacy_ScreenCapture` | `mod.rs` | |

## Diferenças conhecidas em relação ao Windows

| Função | macOS 0.1.0 |
|---|---|
| Live Zoom | Planejado (SCStream contínuo + janela excluída do filtro) |
| Gravação | Planejada (SCStream → AVAssetWriter H.264) |
| Preferências | Edição do `settings.toml` no TextEdit + "Recarregar preferências" (sem janela própria) |
| Notificações | `NSAlert` modal (sem UserNotifications) |

## Diagramas

- [Backend macOS](../../diagrams/png/06-macos-backend.png)
- [Menu bar](../../diagrams/png/18-macos-menu-bar.png)
