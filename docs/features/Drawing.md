# Desenho (Drawing)

**Atalhos:** Ctrl+2 (desenhar sem zoom) · clique esquerdo durante o zoom (desenhar com zoom) · **Estado:** Windows ✅ · macOS 🟡

## Ferramentas

| Ferramenta | Como usar | Implementação |
|---|---|---|
| Caneta livre | Arrastar | `ShapeKind::Freehand`; pontos a menos de 0,75 px do anterior são descartados |
| Linha reta | **Shift** + arrastar | `ShapeKind::Line` |
| Retângulo | **Ctrl** + arrastar | `ShapeKind::Rectangle` |
| Elipse | **Tab** (segurar) + arrastar | `ShapeKind::Ellipse` |
| Seta | **Ctrl+Shift** + arrastar | `ShapeKind::Arrow`, cabeça triangular proporcional à espessura |
| Marca-texto | **Shift + tecla de cor**, depois desenhar | Traço 2,5× mais largo em modo Multiply (escurece o que está embaixo) |
| Texto | **T** | Ver [Annotation](Annotation.md) |
| Borracha | **D** (liga/desliga), clicar ou arrastar sobre itens | Remove o item mais recente atingido (`Canvas::erase_at`) |
| Desfazer | **Ctrl+Z** | Desfaz adição, remoção ou limpeza |
| Limpar | **E** | `Canvas::clear` (desfazível) |
| Quadro branco / negro | **W** / **K** | Alterna o fundo; as anotações são preservadas |
| Espessura | Roda do mouse / ↑ ↓ | 1 a 80 px (passo de 1 px abaixo de 10 px, 2 px acima) |
| Sair do desenho | Esc / clique direito | No zoom, volta a visualizar (descarta as anotações); no Ctrl+2, sai |

O modificador é lido **no instante do clique**, então soltar o Ctrl no meio do traço não muda a forma.

## Cores

| Tecla | Cor | | Tecla | Cor |
|---|---|---|---|---|
| R ou 1 | Vermelho | | O ou 5 | Laranja |
| G ou 2 | Verde | | P ou 6 | Rosa |
| B ou 3 | Azul | | 7 | Branco |
| Y ou 4 | Amarelo | | 8 | Preto |

A cor inicial e a espessura ficam nas Preferências (`draw.color`, `draw.width`). `color` aceita o nome (`red`, `green`…) ou `#RRGGBB`.

## Código

`core/annotation.rs` (modelo), `core/session.rs` (`on_drawing`, `drawing_char`, `shape_for`), `render/lib.rs` (`draw_stroke`).

## Testes

Unitários cobrem cada forma por modificador, undo de cada operação, borracha, limpar com undo e fundos. E2E: evidências `03_draw_shapes_text.png` a `07_draw_nozoom.png`.

## Limitações

- O marca-texto em Multiply quase não aparece sobre fundos escuros (é física do modo de mistura).
- A borracha remove itens inteiros, não pixels.
- Não há seleção/mover itens.

Diagrama: [overlay de anotações](../../diagrams/png/10-overlay-anotacoes.png).
