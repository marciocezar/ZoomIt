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
| Unitários Linux (pixels, keysyms, IPC, portal, gravação, bandeja) | `apps/rustzoom/src/linux/*` | `make test` (pixels/keysyms rodam em qualquer host) | qualquer |
| Tipos Linux (cruzado) | clippy `-D warnings` | `make check-linux` | qualquer |
| E2E Linux | `scripts/test/linux-smoke.sh` (Xvfb + xdotool + ImageMagick) | `make smoke-linux` (Linux) ou `make test-linux-docker` (qualquer host com Docker) | Linux / container |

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

## Teste E2E (Linux, Xvfb)

Sobe um Xvfb próprio (`:97`), pinta um fundo conhecido (`#3366CC` com um quadrado amarelo), inicia o app com HOME, configuração e socket isolados e verifica 27 itens:

- `--selftest-pixels`: R/G/B/branco via `PutImage` → `GetImage`;
- instância única, socket e `~/.config/RustZoom/settings.toml`;
- Ctrl+2 por atalho global: traço vermelho `#E61E1E` e verde `#14AA28` **na tela**, fundo intacto (sem troca R↔B), Ctrl+S (PNG com as mesmas cores), Ctrl+Z e Esc;
- `rustzoom --action snip`: recorte 200×100 no clipboard como `image/png`, com a cor certa;
- Ctrl+1 + roda: o quadrado amarelo do centro passa a cobrir (680,360);
- Ctrl+3 (temporizador);
- Ctrl+5 e Ctrl+Shift+5 com ffmpeg: MP4 H.264 1280×720 e 400×200;
- `--action quit`: processo encerrado, socket removido, log sem erros.

Última execução: `make test-linux-docker` em 2026-12-10, Debian 12 aarch64, rustc 1.100.1 → **27 ok, 0 falhas**, mais pacotes `.tar.gz`/`.deb` instalados e removidos.

## Roteiro de validação Linux (desktop real)

1. `make doctor && make test && make install-linux`.
2. `rustzoom --selftest-pixels` → `resultado: OK`.
3. **X11** (Xfce, Cinnamon, KDE em X11): ícone na bandeja; Ctrl+1/2/3/5/6 funcionam com qualquer janela em foco; o menu do ícone abre cada ação.
4. Desenho completo: Shift (linha), Ctrl (retângulo), Tab (elipse), Ctrl+Shift (seta), marca-texto, T com acentos (´ ~ ^ ç em ABNT2 e US-Intl), W/K, E, D.
5. Ctrl+C no zoom → colar no GIMP/LibreOffice; Ctrl+S → `~/Imagens/RustZoom`.
6. Dois monitores (escalas diferentes): zoom e recorte no monitor do cursor.
7. **Wayland** (GNOME e KDE): atalhos personalizados com `rustzoom --action ...`; captura pelo portal (permissão na 1.ª vez); overlay em tela cheia com foco; clipboard; gravação deve avisar que exige X11.
8. GNOME sem a extensão AppIndicator: notificação "Bandeja indisponível" e o app continua por `--action`.
9. Iniciar com a sessão (menu) → reiniciar a sessão → o app sobe.

Registre os resultados em `reports/Linux_Test_Report.md`.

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
