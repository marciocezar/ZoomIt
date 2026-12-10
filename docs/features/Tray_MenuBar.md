# Bandeja (Windows) e barra de menus (macOS)

## Windows — área de notificação

**Estado:** ✅. O app inicia sem janela, só com o ícone na bandeja (pode ficar no menu "^" de ícones ocultos; arraste-o para a barra para fixar).

| Interação | Efeito |
|---|---|
| Clique esquerdo ou direito no ícone | Abre o menu |
| Duplo clique | Abre as Configurações |

Menu: as 10 ações com o atalho ao lado (Zoom, Desenhar, Temporizador, Live Zoom, Gravar tela, Gravar região, Recortar (copiar), Recortar (salvar PNG), DemoType (planejado), Captura panorâmica (planejado)); com o Live Zoom ativo, o item vira "Desligar Live Zoom", e durante a gravação, "Parar gravação" — **separador** — Mostrar temporizador (mm:ss) (só com o temporizador oculto) · Parar gravação (só durante a gravação) · Abrir pasta de capturas · Abrir pasta de gravações · Configurações... · Iniciar com o Windows ✓ · Sobre o RustZoom — **separador** — Sair.

Robustez: se o Explorer reiniciar, o ícone é recriado (`TaskbarCreated`). Instância única: abrir o RustZoom de novo mostra um aviso, sem duplicar o processo.

## macOS — barra de menus

**Estado:** 🟡 código, não executado. Ícone template (lupa) na barra superior, sem ícone no Dock.

Menu: as mesmas ações (Live Zoom e gravação aparecem como "(planejado)") · Mostrar temporizador · Abrir pasta de capturas · Preferências… (settings.toml) · Recarregar preferências · Permissões… · Iniciar no login · Sobre o RustZoom · Encerrar RustZoom.

Diagramas: [system tray](../../diagrams/png/17-system-tray.png) · [menu bar](../../diagrams/png/18-macos-menu-bar.png).
