# Live Zoom

**Atalho padrão:** Ctrl+4 · **Estado:** Windows ✅ · macOS 🗓️ planejado

## Como funciona (Windows)

O RustZoom **não copia quadros**. Ele usa a **Magnification API** (`magnification.dll`), que pede ao DWM, o compositor do Windows, para ampliar a área de trabalho inteira:

```text
MagInitialize()
MagSetFullscreenTransform(nível, x_origem, y_origem)   ← a cada live_refresh_ms (16 ms)
...
MagSetFullscreenTransform(1.0, 0, 0); MagUninitialize()  ← ao sair
```

- Origem calculada pela mesma `ZoomView` do zoom estático, com o centro suavizado em direção ao cursor (`LiveZoom::tick`). O DWM só é chamado quando a origem ou o nível mudam.
- Como a ampliação acontece no compositor, **não existe captura recursiva** (o efeito "espelho infinito"): nenhuma janela do RustZoom é capturada.
- Os aplicativos continuam interativos: clicar, digitar e rolar funcionam na tela ampliada.

## Controles enquanto ativo

| Entrada | Efeito |
|---|---|
| Ctrl+↑ / Ctrl+↓ | Aumenta/diminui o nível |
| Esc | Sai (atalho global registrado **só** enquanto o Live Zoom está ativo) |
| Ctrl+4 | Sai |
| Ctrl+2 | Congela a imagem ampliada atual e abre o modo desenho sobre ela |
| Ctrl+5 | Grava a tela ampliada (a gravação mantém o Live Zoom) |

## Testes

- E2E: liga/desliga sem erro; evidência `10_live_zoom_gdi.png`, uma captura GDI que já mostra o conteúdo ampliado e atualizado.
- Desempenho: ≈0,6% de um núcleo com o mouse em movimento (o trabalho fica no DWM). O FPS é o do compositor (taxa do monitor); o app não renderiza quadros, por isso não há FPS próprio a medir.

## Limitações

- Esc fica reservado enquanto o Live Zoom está ativo; em outros apps, ele só volta a funcionar após sair.
- A Magnification API amplia **todos** os monitores pela mesma transformação; o centro segue o cursor.
- macOS: exigirá `SCStream` contínuo + overlay excluído do `SCContentFilter`, porque não há API de ampliação do compositor equivalente.

Diagrama: [live zoom](../../diagrams/png/09-live-zoom.png).
