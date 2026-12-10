# Diagramas

Os arquivos `drawio/*.drawio` são **editáveis** no draw.io Desktop ou em app.diagrams.net (XML não comprimido, versionável). As imagens em `png/` são geradas por:

```powershell
make diagrams     # valida o XML e exporta cada .drawio → png/ (CLI do draw.io Desktop)
```

Depois de editar um `.drawio`, rode `make diagrams` de novo. `make docs` falha se algum diagrama não tiver PNG.

Cores: azul = núcleo compartilhado (`rustzoom-core`/`rustzoom-render`) · verde = Windows · vermelho = macOS (compila; **não testado em Mac**) · tracejado = planejado · cinza = SO/externo · amarelo = arquivos.

| # | Diagrama | PNG |
|---|---|---|
| 1 | C1 — Contexto | [png](png/01-c1-contexto.png) |
| 2 | C2 — Containers | [png](png/02-c2-containers.png) |
| 3 | C3 — Componentes (app Windows) | [png](png/03-c3-componentes.png) |
| 4 | Arquitetura Rust (workspace e dependências) | [png](png/04-arquitetura-rust.png) |
| 5 | Backend Windows | [png](png/05-windows-backend.png) |
| 6 | Backend macOS | [png](png/06-macos-backend.png) |
| 7 | Captura de tela | [png](png/07-captura-de-tela.png) |
| 8 | Zoom estático | [png](png/08-zoom.png) |
| 9 | Live Zoom | [png](png/09-live-zoom.png) |
| 10 | Overlay de anotações (máquina de estados) | [png](png/10-overlay-anotacoes.png) |
| 11 | Atalhos globais | [png](png/11-hotkeys-globais.png) |
| 12 | Eventos | [png](png/12-eventos.png) |
| 13 | Threading | [png](png/13-threading.png) |
| 14 | Temporizador | [png](png/14-timer.png) |
| 15 | Gravação | [png](png/15-gravacao.png) |
| 16 | Área de transferência | [png](png/16-clipboard.png) |
| 17 | System tray | [png](png/17-system-tray.png) |
| 18 | macOS — barra de menus | [png](png/18-macos-menu-bar.png) |
| 19 | Build e release | [png](png/19-build-release.png) |
| 20 | Roadmap | [png](png/20-roadmap.png) |

Todos representam o código da versão 0.1.0. Componentes planejados aparecem tracejados e nunca como existentes.
