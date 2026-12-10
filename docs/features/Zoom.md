# Zoom estático

**Atalho padrão:** Ctrl+1 (Windows) · Control+1 (macOS) · **Estado:** Windows ✅ · macOS 🟡 (código, não executado)

## Como funciona

1. A hotkey chega ao thread de UI (`WM_HOTKEY` / Carbon).
2. O backend descobre o monitor sob o cursor e captura **uma imagem** dele (GDI `BitBlt` ou ScreenCaptureKit).
3. Cria uma `Session::new(SessionKind::Zoom, …)` e um `Compositor` com o snapshot.
4. Abre o overlay do tamanho do monitor e anima o nível de 1× até `zoom.initial_level` (padrão 2×, ease-out, `animation_ms` = 160).
5. A cada movimento do mouse, `ZoomView::set_cursor` recalcula a região de origem:

```text
origem = cursor × (1 − 1/nível)     (limitada para não sair da imagem)
tamanho_origem = tela / nível
```

Com essa fórmula, o pixel sob o cursor continua sob o cursor em qualquer nível, e as bordas da tela são alcançáveis movendo o mouse até elas.

## Controles

| Entrada | Efeito |
|---|---|
| Mover o mouse | Desloca a região ampliada |
| Roda / ↑ ↓ | Aumenta/diminui o nível (fator `zoom.step` = 1,25 por passo; 1× a 32×) |
| Clique esquerdo ou tecla de desenho | Trava a vista e entra no modo desenho ([Drawing](Drawing.md)) |
| Ctrl+C / Ctrl+S | Copia/salva o que está na tela ([Screenshot](Screenshot.md)) |
| Esc / clique direito | Sai |
| Ctrl+1 de novo | Sai |

## Código

`crates/rustzoom-core/src/zoom.rs`, `session.rs` (`on_viewing`), `crates/rustzoom-render/src/lib.rs` (`render_base`), `apps/rustzoom/src/win/overlay.rs`, `apps/rustzoom/src/mac/overlay.rs`.

## Testes

- Unitários: `zoom::tests` (limites, ponto fixo sob o cursor, passos, animação) e `render::zoom_magnifies_pixels`.
- E2E: `scripts/test/windows-smoke.ps1`, evidências `01_zoom_2x.png` e `02_zoom_2_5x_pan.png`.
- Desempenho: ativação ≈47 ms (mediana); CPU ≈82% de um núcleo durante o pan contínuo a 1080p.

## Limitações

- O snapshot é estático por definição; para conteúdo em movimento use o [Live Zoom](Live_Zoom.md).
- Um monitor por vez (o do cursor).
- A renderização em CPU pode ficar pesada em telas 4K. Melhoria planejada: escala na GPU/GDI.

Diagrama: [zoom](../../diagrams/png/08-zoom.png).
