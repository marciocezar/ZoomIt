# APIs do Windows usadas pelo RustZoom

Todas são chamadas pelo crate oficial `windows` 0.62. A coluna "Arquivo" aponta para `apps/rustzoom/src/win/`.

| Área | API | Arquivo | Notas |
|---|---|---|---|
| Instância única | `CreateMutexW("Local\\dev.rustzoom.RustZoom.SingleInstance")` + `ERROR_ALREADY_EXISTS` | `mod.rs` | A segunda instância mostra um aviso e sai |
| DPI | `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)` + manifest | `mod.rs`, `resources/rustzoom.manifest` | Coordenadas físicas em todos os monitores |
| Janela oculta | `RegisterClassExW`, `CreateWindowExW` ("RustZoomMain") | `mod.rs` | Recebe hotkeys, bandeja, timers e mensagens internas |
| Loop | `GetMessageW`, `TranslateMessage`, `DispatchMessageW`, `IsDialogMessageW` | `mod.rs` | `IsDialogMessage` dá Tab/Enter à janela de preferências |
| Hotkeys | `RegisterHotKey(MOD_CONTROL \| MOD_SHIFT \| MOD_ALT \| MOD_WIN \| MOD_NOREPEAT)`, `UnregisterHotKey` | `hotkeys.rs` | Falha = conflito com outro programa |
| Bandeja | `Shell_NotifyIconW` (`NIM_ADD/MODIFY/DELETE/SETVERSION`, `NOTIFYICON_VERSION_4`), `RegisterWindowMessageW("TaskbarCreated")` | `tray.rs` | Balões via `NIF_INFO` |
| Ícones | `CreateIconIndirect` a partir do BGRA gerado em código | `tray.rs` | Ícone normal e "gravando" |
| Menu | `CreatePopupMenu`, `AppendMenuW`, `TrackPopupMenu`, `SetForegroundWindow` | `mod.rs` | `SetForegroundWindow` faz o menu fechar ao clicar fora |
| Monitores | `MonitorFromPoint`, `GetMonitorInfoW`, `GetCursorPos` | `util.rs` | O zoom vale para o monitor sob o cursor |
| Captura | `GetDC(NULL)`, `CreateCompatibleDC`, `CreateDIBSection` (top-down), `BitBlt(SRCCOPY \| CAPTUREBLT)`, `DrawIconEx` | `capture.rs` | DIB persistente reaproveitado entre quadros |
| Overlay | `CreateWindowExW(WS_EX_TOPMOST \| WS_EX_TOOLWINDOW, WS_POPUP)`, `SetDIBitsToDevice`, `SetTimer`, `SetCursor`, `SetCapture` | `overlay.rs` | Pinta direto do buffer BGRA |
| Live Zoom | `MagInitialize`, `MagSetFullscreenTransform`, `MagUninitialize` | `live_zoom.rs` | Magnification API (DWM) |
| Exclusão de captura | `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` | `mod.rs` | Indicador REC não aparece no vídeo (Windows 10 2004+) |
| Janela em camadas | `WS_EX_LAYERED` + `SetLayeredWindowAttributes` | `mod.rs` | Indicador REC semitransparente |
| Gravação | `MFStartup`, `MFCreateAttributes`, `MFCreateSinkWriterFromURL`, `MFCreateMediaType`, `MFCreateMemoryBuffer`, `MFCreateSample`, `IMFSinkWriter::{AddStream, SetInputMediaType, BeginWriting, WriteSample, Finalize}` | `recorder.rs` | H.264 em MP4, `MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS` |
| Clipboard | `OpenClipboard`, `EmptyClipboard`, `GlobalAlloc`, `SetClipboardData(CF_DIB)`, `RegisterClipboardFormatW("PNG")` | `clipboard.rs` | Tenta abrir várias vezes se outro app estiver segurando |
| Som | `PlaySoundW(SND_ALIAS "SystemExclamation" \| SND_FILENAME)` | `mod.rs` | Fim do temporizador |
| Preferências | `msctls_hotkey32` (`HKM_SETHOTKEY/GETHOTKEY/SETRULES`), `ChooseFontW`, `InitCommonControlsEx` | `settings_ui.rs` | Controles nativos |
| Fontes | Registro `HKLM/HKCU\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts` | `fonts.rs` | Família → arquivo .ttf |
| Autostart | `RegSetValueExW`/`RegDeleteValueW` em `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` | `util.rs` | Por usuário, sem admin |
| Pastas | `SHGetKnownFolderPath(FOLDERID_Pictures / FOLDERID_Videos)` | `util.rs` | Respeita redirecionamento (ex.: OneDrive) |
| Abrir pastas/arquivos | `ShellExecuteW("open")` | `util.rs` | |

## Recursos do executável

- `resources/rustzoom.manifest`: `asInvoker` (nunca pede admin), PerMonitorV2, Common Controls v6.
- `resources/rustzoom.rc`: ícone (ID 1), manifest e `VERSIONINFO` (0.1.0).
- `build.rs`: compila o `.rc` com `embed-resource` só quando o alvo é Windows.

## Diagramas

- [Backend Windows](../../diagrams/png/05-windows-backend.png)
- [System tray](../../diagrams/png/17-system-tray.png)
- [Gravação](../../diagrams/png/15-gravacao.png)
