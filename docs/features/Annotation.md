# Anotações: modelo e texto

## Modelo de dados (`rustzoom-core::annotation`)

```rust
enum Item { Stroke(Stroke), Text(TextItem) }
struct Stroke { kind: ShapeKind, points: Vec<Point>, color: Color, width: f32, highlighter: bool }
struct TextItem { pos: Point, text: String, size: f32, color: Color }
enum Background { Snapshot, Whiteboard, Blackboard }

struct Canvas {
    items: Vec<Item>,
    history: Vec<Op>,      // Added(idx) | Removed(idx, Item) | Cleared(Vec<Item>)
    background: Background,
    revision: u64,         // muda a cada alteração → chave de cache do render
}
```

O **histórico de operações**, em vez de "remover o último item", permite desfazer qualquer ação: uma borracha que removeu o terceiro item volta para a posição certa, e "limpar tudo" volta inteiro.

As coordenadas dos itens ficam no **espaço da tela exibida** (após o zoom). Ao desenhar no zoom, a vista é travada, então as anotações ficam alinhadas com a imagem ampliada e são exportadas juntas.

## Texto

| Entrada | Efeito |
|---|---|
| T | Inicia o texto na posição do cursor, com a cor atual |
| Digitar | Insere caracteres. Usa `WM_CHAR`/`characters`, ou seja, o layout do teclado do SO (acentos, ç, teclas mortas) |
| Backspace | Apaga o último caractere |
| Enter | Nova linha (texto de várias linhas) |
| Esc / clique direito | Confirma o texto e volta ao desenho |
| Clique esquerdo | Confirma o texto atual e começa outro no ponto clicado |
| ↑ ↓ (ou roda) | Aumenta/diminui o tamanho da fonte (8–300) |
| Ctrl+Z | Apaga o texto em edição; se vazio, desfaz o último item |
| Ctrl+C / Ctrl+S | Copia/salva a tela (com o texto em edição) |

**Fonte:** família em `draw.font_family` (padrão Segoe UI / Helvetica) ou arquivo explícito em `draw.font_file`. No Windows, a janela de Preferências tem o botão "Fonte…" (`ChooseFontW`). O texto é rasterizado por `ab_glyph` + tiny-skia, com o mesmo resultado nas duas plataformas.

**Bug corrigido durante os testes:** a tecla T gerava também o caractere "t" (`WM_CHAR`), que aparecia no início do texto. A sessão agora descarta esse primeiro caractere (`swallow_text`). Há um teste de regressão.
