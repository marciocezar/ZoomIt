# Fundamentos: como um app de zoom e anotação funciona por dentro

Este texto explica os conceitos de sistema usados pelo RustZoom, do mais geral ao mais específico. Para os detalhes de cada API, veja [Windows APIs](../windows/Windows_APIs.md) e [macOS APIs](../macos/macOS_APIs.md).

## 1. Eventos e o loop de mensagens

Aplicativos gráficos não "rodam em loop" fazendo trabalho. Eles **esperam eventos**:

```text
while GetMessageW(&msg) {          // bloqueia: CPU zero enquanto nada acontece
    TranslateMessage(&msg);         // tecla → caractere (WM_CHAR), respeitando o layout
    DispatchMessageW(&msg);         // chama o "window procedure" da janela-alvo
}
```

No macOS, o equivalente é o *run loop* do `NSApplication` (`app.run()`), que entrega `NSEvent`s às views.

Eventos que o RustZoom recebe:

- **Hotkey** (`WM_HOTKEY` / Carbon `kEventHotKeyPressed`): o usuário apertou Ctrl+1.
- **Entrada no overlay**: mouse, roda e teclas (`WM_MOUSEMOVE`, `WM_KEYDOWN`, `WM_CHAR` / `mouseDragged:`, `keyDown:`).
- **Timers do SO** (`WM_TIMER` / `NSTimer`): animação do zoom, relógio do temporizador.
- **Bandeja** (`WM_APP+1` com o evento do ícone) / **menu** (`menuAction:`).
- **Mensagens internas** (`WM_APP+2`): a thread de gravação avisando que terminou.

Diagrama: [eventos](../../diagrams/png/12-eventos.png).

## 2. Threads

Regra de ouro das GUIs: **só o thread que criou a janela mexe nela**. O RustZoom segue isso:

- Tudo que é UI roda no thread principal.
- Só trabalho longo e contínuo (codificar vídeo) vai para outro thread. Esse thread se comunica por mensagens (`PostMessageW`) e por um `AtomicBool` de parada.

Em Rust, isso aparece no tipo: dados de UI ficam em `thread_local!` + `RefCell`. Ficam assim acessíveis apenas ao thread principal, sem `Mutex`, e o compilador impede o envio a outra thread.

## 3. Captura de tela

Capturar a tela é copiar o conteúdo já composto pelo gerenciador de janelas:

| Técnica | Como funciona | Uso no RustZoom |
|---|---|---|
| **GDI `BitBlt`** (Windows) | Copia pixels do DC da tela para um bitmap em memória. Com `CAPTUREBLT`, inclui janelas em camadas | Zoom, recorte e gravação |
| **Windows Graphics Capture** | API WinRT moderna via GPU (Direct3D), com quadros entregues por evento | Roadmap (gravação com menos CPU) |
| **Magnification API** | O próprio DWM amplia a tela; o app só diz o centro e o nível | Live Zoom |
| **ScreenCaptureKit** (macOS 12.3+) | API moderna; `SCScreenshotManager` (14+) tira uma imagem | Zoom e recorte no macOS |
| **`CGDisplayCreateImage`** | API antiga do Core Graphics | Fallback no macOS |

### DPI e Retina: pixels físicos × lógicos

Com escala de 150%, uma tela 2880×1620 física "parece" 1920×1080 lógica. Se o app não declarar suporte a DPI, o Windows mente as coordenadas e estica a janela, deixando o zoom borrado. O RustZoom declara **PerMonitorV2** no manifest e trabalha sempre em **pixels físicos**. No macOS, os eventos vêm em *pontos* e são multiplicados pelo `backingScaleFactor` (2,0 em Retina).

## 4. Overlays

Um overlay é uma janela **sem borda, sempre no topo, do tamanho do monitor**. Ela mostra uma imagem (o snapshot ampliado e as anotações) e captura mouse e teclado. Os outros apps continuam intactos por baixo; quando o overlay fecha, tudo volta.

Diagrama: [overlay de anotações](../../diagrams/png/10-overlay-anotacoes.png).

## 5. GPU × CPU

Compor 1920×1080 pixels a cada movimento do mouse é muito trabalho:

- **CPU (tiny-skia)**: simples, portável e determinístico, mas cerca de 82% de um núcleo durante o pan contínuo.
- **GPU** (Direct2D/Direct3D/Metal): escala quase gratuita, mas exige código diferente por SO e gerenciamento de dispositivos.

O RustZoom 0.1 escolhe CPU para zoom e anotação e delega à GPU/DWM o que é contínuo (Live Zoom pela Magnification; codificação H.264 por hardware no Media Foundation, quando disponível).

## 6. Hotkeys globais

Um atalho global funciona mesmo com outro app em foco. Duas formas:

1. **Registro no SO** (`RegisterHotKey`, Carbon `RegisterEventHotKey`): o SO avisa só quando a combinação exata ocorre. Não lê outras teclas e falha se outro programa já registrou a mesma combinação, o que permite **detectar conflitos**. É o que o RustZoom usa.
2. **Hook de teclado** (`SetWindowsHookEx`, `CGEventTap`): vê *todas* as teclas. É mais poderoso e mais invasivo, e no macOS exige permissão de Monitoramento de Entrada. **Não usado.**

## 7. System tray e menu bar

- Windows: `Shell_NotifyIconW` adiciona um ícone à área de notificação. Cliques chegam como mensagem para uma janela (oculta) do app. Se o Explorer reiniciar, ele transmite `TaskbarCreated`, e o app precisa readicionar o ícone.
- macOS: `NSStatusBar.systemStatusBar.statusItemWithLength` cria um item na barra de menus com um `NSMenu`. Um ícone *template* (preto + alfa) é recolorido automaticamente para o tema claro/escuro. `LSUIElement`/política `Accessory` evitam o ícone no Dock.

## 8. Clipboard

A área de transferência guarda o mesmo conteúdo em **vários formatos**, e quem cola escolhe o melhor que entende. O RustZoom publica:

- Windows: `CF_DIB` (bitmap clássico, entendido por todos) **e** `"PNG"` (formato registrado, preferido pelo Office e navegadores, preserva qualidade).
- macOS: `public.png` (`NSPasteboardTypePNG`).

## 9. Gravação de tela

```text
captura de quadro ──► amostra de vídeo (RGB32) ──► codificador H.264 ──► multiplexador MP4 ──► arquivo
     BitBlt              IMFSample                  (hardware, se houver)      IMFSinkWriter
```

O codificador comprime as diferenças entre quadros. O SinkWriter cuida do contêiner MP4 e dos tempos (timestamps em unidades de 100 ns). Ao parar, `Finalize()` grava o índice; sem ele, o arquivo fica ilegível. Por isso a gravação é sempre encerrada de forma ordenada, inclusive ao sair do app.
