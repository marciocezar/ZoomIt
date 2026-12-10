# Changelog

Formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/); versionamento [SemVer](https://semver.org/lang/pt-BR/).

## [0.1.0] — 2026-12-10

### Adicionado

- Workspace Rust (`rustzoom-core`, `rustzoom-render`, `rustzoom`), edition 2024.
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
