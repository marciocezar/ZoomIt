# Estratégia de testes

| Camada | Onde | Como rodar | Host |
|---|---|---|---|
| Unitários do núcleo (46) | `crates/rustzoom-core/src/*` (`#[cfg(test)]`) | `make test` | qualquer |
| Unitários de render (11) | `crates/rustzoom-render/src/lib.rs` | `make test` | qualquer |
| Lint / tipos | clippy `-D warnings` | `make lint`, `make check-macos` | qualquer |
| E2E Windows | `scripts/test/windows-smoke.ps1` | `make smoke-windows` | Windows, sessão interativa |
| Desempenho Windows | `scripts/test/windows-perf.ps1` | `powershell -File scripts/test/windows-perf.ps1` | Windows, sessão interativa |
| Verificação de vídeo | `apps/rustzoom/examples/mp4_frame.rs` | `cargo run --release -p rustzoom --example mp4_frame -- <mp4> <seg> <png>` | Windows |
| macOS | roteiro manual abaixo | — | **Mac real (pendente)** |

## O que os unitários cobrem

- **Estado/sessão:** transições Viewing↔Drawing↔Typing, Esc e clique direito em cada modo, Ctrl+2 sobre o zoom, recorte (normalização, mínimo, propósito), cursor por modo.
- **Zoom:** nível mínimo e máximo, passos, ponto fixo sob o cursor, limites nas bordas, animação ease-out.
- **Coordenadas e geometria:** retângulos normalizados, `distance_to_segment`, *hit-test* de cada forma.
- **Ferramentas:** forma por modificador, cores por letra e dígito, marca-texto, espessura, texto (incluindo a regressão do "t" extra), borracha.
- **Undo:** desfazer adição, borracha e limpeza.
- **Timer:** pausa, ajuste, limites, expiração, formatação com arredondamento para cima.
- **Configurações e serialização:** ida e volta TOML, arquivo parcial, saneamento, TOML inválido, conflitos e erros de atalho.
- **Atalhos:** parse, exibição Windows/mac, erros (sem modificador, tecla desconhecida).
- **Nomes de arquivo:** formato com data e sufixo único.
- **Render:** nível 1 reproduz o snapshot, ampliação de pixels, ordem BGRA, todas as formas, fundos e PNG, recorte, escurecimento do snip, temporizador e texto com fonte real.

## Teste E2E (Windows)

O script inicia o app, injeta teclado e mouse com `SendInput` e verifica 17 itens: zoom, desenho, Ctrl+C, Ctrl+S, Esc, Ctrl+2, recorte 400×200 no clipboard, temporizador (abrir, H, reabrir, Esc), Live Zoom, indicador REC, MP4 gerado e processo vivo. As evidências ficam em `reports/evidence/windows/`.

> Durante o teste (≈1 min), não use o computador.

## Roteiro de validação macOS (a executar em um Mac)

1. `make doctor && make setup-macos && make test` → todos os testes passam.
2. `make package-macos` → `.app` válido (`codesign --verify`) e DMG montável.
3. Abrir o app: ícone na barra de menus, sem ícone no Dock.
4. Control+1 → pedido de Gravação de Tela. Conceder, reabrir e testar de novo: zoom 2× nítido em Retina.
5. Roda/setas, clique+arrastar, Shift/Control/Tab/Control+Shift, cores, T com acentos, ⌘Z, E, W/K.
6. ⌘C → colar no Preview (Arquivo › Novo da Área de Transferência); ⌘S → PNG em ~/Pictures/RustZoom.
7. Control+6 / Control+Shift+6.
8. Control+3: Espaço, ↑↓, H, Control+3, Esc; som ao terminar.
9. Monitor externo com escala diferente: zoom no monitor do cursor.
10. Permissões…, Iniciar no login (com o app em /Applications), Recarregar preferências, Encerrar.
11. Suspender e retomar, trocar de resolução: os atalhos continuam funcionando.

Registre os resultados em `reports/macOS_Test_Report.md`.
