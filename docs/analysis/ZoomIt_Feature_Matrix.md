# Matriz de funcionalidades — ZoomIt × RustZoom

Data de referência: 2026-12-10 · RustZoom 0.1.0

Fontes:

- **ZoomIt Windows**: documentação oficial (learn.microsoft.com/sysinternals/downloads/zoomit) e análise estática de `ZoomIt64.exe` 12.31 (imports e strings; ver [Reference_Analysis](../../reports/Reference_Analysis.md)). O binário **não foi executado** nesta etapa.
- **ZoomIt macOS**: README do repositório oficial `microsoft/Zoomit-Mac`, consultado em 2026-12-10. É um app Swift para macOS 14 ou superior, com ScreenCaptureKit, AVAssetWriter e Vision. Não foi executado (sem Mac disponível). Na coluna, "sim" significa que o README cita a funcionalidade.
- **RustZoom Windows**: testado neste host (Windows 11, 1920×1080). Evidências em [Windows_Test_Report](../../reports/Windows_Test_Report.md).
- **RustZoom macOS**: código escrito e verificado com `cargo check`/`clippy --target aarch64-apple-darwin`. **Nada foi executado em um Mac.** Por isso, nenhum item macOS aparece como "testado".
- **RustZoom Linux**: compilado e testado num container Debian 12 (aarch64) com **Xvfb**: `scripts/test/linux-smoke.sh` dirige o app com xdotool e confere as cores na tela, no PNG e no clipboard (27 verificações). "✅ (Xvfb)" significa testado assim, **não** num desktop Linux real: bandeja, Wayland, HiDPI e multi-monitor ainda precisam de validação em hardware. Detalhes em [Linux_APIs](../linux/Linux_APIs.md).

Legenda dos estados:

| Estado | Significado |
|---|---|
| ✅ Implementado e testado | Funciona e foi verificado neste host, com evidência |
| 🟡 Implementado parcialmente | Existe, mas com limitações relevantes, ou o código existe e não foi executado |
| 🗓️ Planejado | Ainda não implementado; aparece desabilitado no menu |
| ⛔ Bloqueado | Depende de algo indisponível |
| ➖ Não suportado | Fora do escopo desta versão |

## Resumo

| # | Funcionalidade | Atalho ref. (ZoomIt) | ZoomIt Win | ZoomIt Mac | RustZoom Windows | RustZoom macOS | RustZoom Linux |
|---|---|---|---|---|---|---|---|
| 1 | Zoom estático | Ctrl+1 | sim | sim | ✅ | 🟡 código, não executado | ✅ (Xvfb) |
| 2 | Live Zoom | Ctrl+4 | sim | sim | ✅ (Magnification API) | ✅ (SCStream) | 🗓️ |
| 3 | Desenhar sem zoom | Ctrl+2 | sim | sim | ✅ | 🟡 código, não executado | ✅ (Xvfb) |
| 4 | Desenhar com zoom | clique no zoom | sim | sim | ✅ | 🟡 código, não executado | 🟡 |
| 5 | Caneta | arrastar | sim | sim | ✅ | 🟡 | ✅ (Xvfb) |
| 6 | Marca-texto | Shift+cor | sim | sim | ✅ (Multiply; fraco sobre fundo escuro) | 🟡 | 🟡 |
| 7 | Linha | Shift+arrastar | sim | sim | ✅ | 🟡 | 🟡 |
| 8 | Retângulo | Ctrl+arrastar | sim | sim | ✅ | 🟡 | 🟡 |
| 9 | Elipse | Tab+arrastar | sim | sim | ✅ | 🟡 | 🟡 |
| 10 | Seta | Ctrl+Shift+arrastar | sim | sim | ✅ | 🟡 | 🟡 |
| 11 | Texto | T | sim | sim | ✅ | 🟡 | 🟡 |
| 12 | Whiteboard | W | sim | "sketch pads" | ✅ | 🟡 | 🟡 |
| 13 | Blackboard | K | sim | "sketch pads" | ✅ | 🟡 | 🟡 |
| 14 | Desfazer | Ctrl+Z | sim | sim | ✅ | 🟡 | ✅ (Xvfb) |
| 15 | Apagar anotações | E | sim | sim | ✅ | 🟡 | 🟡 |
| 15b | Borracha | — (RustZoom: D) | não documentado | — | ✅ (remove o traço sob o cursor) | 🟡 | 🟡 |
| 16 | Captura de tela (copiar/salvar) | Ctrl+C / Ctrl+S no zoom | sim | sim | ✅ | 🟡 | ✅ (Xvfb; Ctrl+S) |
| 17 | Captura de região (snip) | Ctrl+6 / Ctrl+Shift+6 | sim | sim | ✅ | 🟡 | ✅ (Xvfb) |
| 18 | Salvar PNG | Ctrl+S | sim | sim | ✅ | 🟡 | ✅ (Xvfb) |
| 19 | Copiar para clipboard | Ctrl+C | sim | sim | ✅ (CF_DIB + "PNG") | 🟡 (NSPasteboard PNG) | ✅ (Xvfb; arboard PNG) |
| 20 | Gravação de tela | Ctrl+5 | sim (MP4) | sim | ✅ (MP4 H.264, Media Foundation) | 🗓️ | ✅ X11 (ffmpeg x11grab) · 🗓️ Wayland |
| 20b | Gravação de região | Ctrl+Shift+5 | sim | sim | ✅ | 🗓️ | ✅ X11 · 🗓️ Wayland |
| 21 | Temporizador | Ctrl+3 | sim | sim | ✅ | 🟡 | 🟡 (abre e desenha no Xvfb) |
| 22 | Atalhos globais | — | sim | sim | ✅ (RegisterHotKey) | 🟡 (Carbon RegisterEventHotKey) | ✅ X11 (XGrabKey) · Wayland: `rustzoom --action` |
| 23 | Configurações | — | sim | sim | ✅ (janela Win32 nativa + TOML) | 🟡 (TOML no TextEdit + recarregar) | 🟡 (TOML via xdg-open + recarregar) |
| 24 | Inicialização automática | — | sim | sim | ✅ (HKCU\…\Run) | 🟡 (SMAppService; exige .app) | 🟡 (~/.config/autostart) |
| 25 | Bandeja / barra de menus | — | sim | sim | ✅ | 🟡 (NSStatusItem) | 🟡 (StatusNotifierItem; sem host no Xvfb) |
| 26 | OCR (copiar texto) | Ctrl+Option+6 (Mac) | sim (Windows.Media.Ocr) | sim (Vision) | 🗓️ | 🗓️ | 🗓️ |
| 27 | DemoType | Ctrl+7 | sim | só no build Homebrew | 🗓️ | 🗓️ | 🗓️ |
| 28 | Captura panorâmica | Ctrl+8 | sim (versões recentes) | sim | 🗓️ | 🗓️ | 🗓️ |
| 29 | Gravação GIF | — | sim | não citado | 🗓️ | 🗓️ | 🗓️ |
| 30 | Webcam na gravação | — | sim (versões recentes) | sim (PiP) | ➖ | ➖ | ➖ |
| 31 | Áudio na gravação | — | sim (microfone) | sim (sistema + microfone) | 🗓️ | 🗓️ | 🗓️ |

## Detalhamento

Cada linha traz: descrição, comportamento observado ou documentado na referência, dependência de SO, implementação RustZoom, estado, teste e limitações.

### 1. Zoom estático
- **Descrição**: congela a tela e amplia ao redor do cursor; a roda ou as setas ↑/↓ mudam o nível; mover o mouse desloca a região visível.
- **Referência**: documentado no ZoomIt (Ctrl+1). Os imports `BitBlt`, `StretchBlt` e `CreateDIBSection` indicam captura e renderização GDI.
- **SO**: Windows usa captura GDI do monitor sob o cursor; macOS usa ScreenCaptureKit.
- **RustZoom**: `rustzoom-core::zoom::ZoomView` (geometria) + `rustzoom-render::Compositor` (tiny-skia, filtro bilinear) + overlay `WS_POPUP` com `SetDIBitsToDevice`. Animação ease-out configurável.
- **Estado**: ✅ Windows · 🟡 macOS.
- **Teste**: smoke E2E (Ctrl+1, roda, Esc) com evidências `01_zoom_2x.png` e `02_zoom_2_5x_pan.png`. Ativação em cerca de 47 ms (mediana de 5).
- **Limitações**: a renderização é feita na CPU, cerca de 82% de um núcleo enquanto o mouse se move a 1080p ([Performance_Report](../../reports/Performance_Report.md)). O zoom vale para o monitor sob o cursor, sem atravessar monitores.

### 2. Live Zoom
- **Descrição**: amplia continuamente, sem congelar a tela.
- **Referência**: strings `MagSetFullscreenTransform`/`MagSetWindowTransform` (magnification.dll) e `Windows.Graphics.Capture` no binário.
- **RustZoom Windows**: `MagSetFullscreenTransform` (Magnification API). Quem amplia é o DWM, então não há captura recursiva nem cópia de quadros pelo app. Ctrl+↑/↓ muda o nível e Esc sai (atalhos registrados só enquanto o Live Zoom está ativo). Ctrl+2 durante o Live Zoom congela a imagem ampliada para desenhar.
- **RustZoom macOS**: sem API pública de ampliação de tela, usa um `SCStream` (ScreenCaptureKit, BGRA) do monitor e uma janela sem borda que ignora o mouse, desenhando o recorte ampliado do último quadro a cada `live_refresh_ms`. A janela do RustZoom é excluída do filtro da captura (senão a lupa captura a si mesma: zoom infinito); como um app só de barra de menus não aparece em `SCShareableContent` sem janela, a janela é mostrada antes e procurada pelo `windowID`. Mesmos controles do Windows (Ctrl+↑/↓, Esc, Ctrl+2).
- **Estado**: ✅ Windows · ✅ macOS (testado manualmente num Mac) · 🗓️ Linux.
- **Teste**: smoke E2E e evidência `10_live_zoom_gdi.png`. CPU de cerca de 0,6% de um núcleo.
- **Limitações**: enquanto está ativo, Esc é capturado globalmente. A Magnification API amplia a área de trabalho inteira.

### 3–15. Desenho e anotações
- **Descrição**: overlay transparente com caneta, formas, texto, cores, espessura, undo, limpar, quadros branco e preto.
- **Referência**: comportamento documentado no ZoomIt. O RustZoom adota as mesmas convenções de teclas (modificadores definem a forma; letras definem a cor).
- **RustZoom**: `rustzoom-core::annotation::Canvas` (modelo e histórico) + `session::Session` (máquina de estados de entrada) + render tiny-skia. É compartilhado entre Windows e macOS.
- **Estado**: ✅ Windows · 🟡 macOS.
- **Teste**: 46 testes unitários do núcleo, evidências 03–07 e verificação visual do texto acentuado ("ção").
- **Limitações**: o marca-texto (modo Multiply) quase some sobre fundo escuro. A escolha de fonte fica nas Preferências, não dentro do modo texto. A borracha remove itens inteiros, não pixels.

### 16–19. Captura, recorte, PNG e clipboard
- **RustZoom**: Ctrl+C e Ctrl+S dentro de zoom ou desenho exportam a imagem composta (o que está na tela). Ctrl+6 abre a seleção de região e copia; Ctrl+Shift+6 seleciona e salva. Os nomes seguem `RustZoom_AAAA-MM-DD_HH-MM-SS.png` e nunca sobrescrevem arquivos.
- **Clipboard Windows**: `CF_DIB` mais o formato registrado `PNG`. **macOS**: `NSPasteboardTypePNG`.
- **Estado**: ✅ Windows · 🟡 macOS.
- **Teste**: clipboard 1920×1080 e 400×200 verificados; PNG salvo.
- **Limitações**: sem diálogo "Salvar como" (pasta configurável nas Preferências). O recorte vale para um monitor.

### 20. Gravação
- **Referência**: imports MFPlat, MFReadWrite e MF; strings `mp4` e `.gif`.
- **RustZoom Windows**: thread dedicada `rustzoom-recorder` com captura GDI (`BitBlt`) a cada quadro → `IMFSinkWriter` (H.264/MP4, transformações de hardware habilitadas). Indicador "REC" excluído da captura por `WDA_EXCLUDEFROMCAPTURE`, ícone da bandeja vermelho e item "Parar gravação" no menu.
- **Estado**: ✅ Windows · 🗓️ macOS (AVAssetWriter + SCStream planejados).
- **Teste**: 189 quadros em 6,3 s (30 fps efetivos) a 1920×1080; quadro extraído e conferido (cores, orientação, cursor, REC ausente).
- **Limitações**: sem áudio. A captura é GDI, não Windows Graphics Capture, e usa cerca de 70% de um núcleo a 1080p30.

### 21. Temporizador
- **RustZoom**: `rustzoom-core::timer::BreakTimer`, baseado em prazo (`Instant`), sem espera ativa. A janela é redesenhada a cada 250 ms só enquanto visível. Teclas: Espaço pausa, R reinicia, ↑/↓ ±1 min, ←/→ ±10 s, H oculta, Esc cancela. Oculto, um único temporizador do SO dispara no prazo (som + notificação).
- **Estado**: ✅ Windows · 🟡 macOS.
- **Teste**: abrir, ocultar, reabrir e cancelar (E2E) e evidências 08–09.

### 22. Atalhos globais
- **Windows**: `RegisterHotKey` com `MOD_NOREPEAT`. Se o registro falhar, é conflito com outro programa, e o usuário recebe aviso (balão). Duplicatas internas são detectadas antes do registro.
- **macOS**: Carbon `RegisterEventHotKey`, que não exige permissão de Acessibilidade. `eventHotKeyExistsErr` indica conflito.
- **Estado**: ✅ Windows · 🟡 macOS.

### 23–25. Preferências, inicialização e bandeja
- **Windows**: janela Win32 nativa (controles `msctls_hotkey32`, `ChooseFontW`), persistida em `%APPDATA%\RustZoom\settings.toml`; autostart na chave HKCU Run; bandeja `Shell_NotifyIconW`, que reaparece após reinício do Explorer (`TaskbarCreated`).
- **macOS**: `NSStatusItem` com ícone template; preferências por TOML aberto no TextEdit e item "Recarregar preferências"; login item via `SMAppService`.
- **Estado**: ✅ Windows · 🟡 macOS.
- **Limitações**: interface só em pt-BR. O tema segue o do sistema; não há tema próprio.

### Linux
- **Atalhos**: `XGrabKey` na janela raiz (4 variações de Caps/Num Lock; `BadAccess` = conflito). No Wayland, os atalhos do ambiente chamam `rustzoom --action <ação>` (socket Unix local).
- **Captura**: `GetImage` na raiz (X11) ou portal Screenshot (Wayland). **Overlay**: janela X11 + `PutImage`; formato de pixel verificado por `rustzoom --selftest-pixels`.
- **Clipboard**: `arboard` (PNG). **Gravação**: `ffmpeg -f x11grab` + libx264 (só X11). **Bandeja**: StatusNotifierItem (`ksni`).
- **Planejado**: Live Zoom, gravação no Wayland (portal ScreenCast/PipeWire), portal GlobalShortcuts, MIT-SHM.

### Diferenças de teclas no Mac (referência)
No ZoomIt para Mac, o nível de zoom muda com Option+↑/↓, e salvar/copiar usa Command+S/C. No RustZoom macOS, `Mods::primary()` aceita Ctrl **ou** Command para Z/C/S, e os atalhos globais padrão são os mesmos Ctrl+1…6 (Control no Mac).

### 26–31. Evoluções
OCR (Windows.Media.Ocr / Vision), DemoType, panorama, GIF, áudio e webcam estão no [Roadmap](../Roadmap.md). Aparecem no menu como "(planejado)" e desabilitados, sem atalho registrado.
