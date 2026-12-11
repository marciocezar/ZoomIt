# Changelog

Formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/); versionamento [SemVer](https://semver.org/lang/pt-BR/).

## [Não lançado]

## [0.2.0] — 2026-12-11

### Adicionado

- **macOS:** Live Zoom (Ctrl+4) via ScreenCaptureKit (`SCStream`), com Ctrl+↑/↓, Esc e Ctrl+2 para congelar e desenhar.
- Fontes de reserva no texto: caracteres que faltam na fonte escolhida (ex.: setas ↑↓←→ na Helvetica) vêm de uma fonte do sistema que os tenha.

### Corrigido

- **macOS:** tela do zoom azulada e cores das anotações trocadas (`NSBitmapImageRep` guardava ARGB; agora `CGBitmapContext` BGRA).
- **macOS:** setas da linha de ajuda do temporizador apareciam como quadradinhos.

### Adicionado (Linux)

- **Linux (X11; Wayland via XWayland):**
  - app de bandeja StatusNotifierItem (`ksni`), com menu de ações e estado de gravação;
  - atalhos globais configuráveis (`XGrabKey`, detecção de conflito) e `xoomit --action <ação>` por socket Unix (atalhos no Wayland, scripts, instância única);
  - captura por `GetImage` (X11) ou portal Screenshot (Wayland), multi-monitor (RandR);
  - overlay X11 com zoom, desenho, texto com teclas mortas (pt-BR), recorte e temporizador;
  - clipboard PNG (`arboard`, recuo `wl-copy`/`xclip`), PNG em `~/Imagens/XoomIt`;
  - gravação MP4 via `ffmpeg -f x11grab` (X11);
  - iniciar com a sessão (`~/.config/autostart`), configuração em `~/.config/XoomIt`;
  - `xoomit --selftest-pixels` (verificação empírica do formato de pixel);
  - `make check-linux`, `smoke-linux`, `test-linux-docker`, `package-linux` (`.tar.gz` + `.deb`), `install-linux`, `uninstall-linux`, `doctor-linux`, `setup-linux` (`DEPS=1` instala os pacotes do sistema);
  - `make.ps1`: `check-linux`, `test-linux-docker` e mensagem clara nos alvos que exigem Linux.

## [0.1.0] — 2026-12-10

### Adicionado

- Workspace Rust (`xoomit-core`, `xoomit-render`, `xoomit`), edition 2024.
- **Windows:**
  - bandeja do sistema;
  - instância única;
  - atalhos globais configuráveis com detecção de conflito;
  - zoom estático animado;
  - Live Zoom (Magnification API);
  - desenho (caneta, linha, retângulo, elipse, seta, marca-texto, texto, borracha, 8 cores, espessura, desfazer, limpar, quadro branco e negro);
  - copiar e salvar a tela;
  - recorte de região para o clipboard ou para PNG;
  - temporizador (pausa, ajuste, ocultar e reabrir, som);
  - gravação MP4 H.264 de monitor e região, com indicador REC excluído da captura;
  - janela de Preferências nativa;
  - iniciar com o Windows;
  - tela Sobre.
- **macOS (não testado em hardware):**
  - app de barra de menus;
  - atalhos Carbon;
  - captura por ScreenCaptureKit com fallback CoreGraphics;
  - overlay AppKit com zoom, desenho, recorte e temporizador;
  - clipboard PNG;
  - alerta de permissões;
  - login item (SMAppService).
- Ícone original desenhado em código (`.ico`, PNGs e template para a barra de menus).
- Makefile multiplataforma + `make.ps1`.
- Scripts de diagnóstico, setup, análise de referência, pacote Windows (ZIP + instalador por usuário), pacote macOS (`.app`, DMG, assinatura e notarização opcionais) e checksums.
- Testes: 57 unitários, E2E Windows (17 verificações) e script de desempenho.
- Documentação completa em pt-BR, 20 diagramas draw.io com PNG e relatórios.

### Corrigido (durante o desenvolvimento)

- A tecla T inseria "t" no início do texto.
- Métricas de fonte: escala por `units_per_em` e altura de linha.
- O Makefile no Windows usava o PowerShell 32-bit (WOW64) por causa do Make 32-bit.

### Limitações conhecidas

- Zoom estático renderizado na CPU (≈82% de um núcleo durante o pan a 1080p).
- Gravação sem áudio.
- macOS sem Live Zoom e sem gravação.
- O marca-texto quase não aparece sobre fundos escuros.
