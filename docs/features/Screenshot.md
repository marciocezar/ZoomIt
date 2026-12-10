# Captura de tela (Screenshot)

**Estado:** Windows ✅ · macOS 🟡

Dentro do **zoom** (Ctrl+1) ou do **desenho** (Ctrl+2):

| Tecla | Efeito |
|---|---|
| Ctrl+C | Copia para a área de transferência a imagem **como está na tela** (região ampliada + anotações) |
| Ctrl+S | Salva essa imagem em PNG na pasta de capturas |

No macOS, Command+C / Command+S também funcionam (`Mods::primary()` aceita Ctrl ou Command).

## Arquivos

- Pasta padrão: `<Imagens>/RustZoom` (Windows: `FOLDERID_Pictures`, que respeita o OneDrive; macOS: `~/Pictures/RustZoom`). Configurável em `capture.directory`.
- Nome: `RustZoom_AAAA-MM-DD_HH-MM-SS.png`. Se já existir, vira `_2`, `_3`… e **nunca sobrescreve**.
- PNG RGB opaco (o canal alfa é forçado a 255).

## Área de transferência

- Windows: `CF_DIB` (32 bpp, bottom-up) **e** o formato registrado `PNG`. Word, Paint, Teams e navegadores colam sem perda.
- macOS: `NSPasteboardTypePNG`.

Para a tela inteira sem zoom, use Ctrl+2 e Ctrl+C/S, ou o recorte ([Snip](Snip.md)).

Diagrama: [captura](../../diagrams/png/07-captura-de-tela.png) · [clipboard](../../diagrams/png/16-clipboard.png).
