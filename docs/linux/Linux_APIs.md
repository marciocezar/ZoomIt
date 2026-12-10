# Backend Linux — APIs, decisões e limitações

Código: [`apps/rustzoom/src/linux/`](../../apps/rustzoom/src/linux/). Como no Windows e no macOS, toda a lógica de zoom, desenho, recorte e temporizador vem de `rustzoom-core` e `rustzoom-render`; o backend só faz a ponte com o sistema.

## Peças

| Peça | Módulo | Implementação | Crate |
|---|---|---|---|
| Conexão gráfica | `x11.rs` | X11 (Xorg) ou XWayland, protocolo puro em Rust | `x11rb` |
| Atalhos globais | `hotkeys.rs` | `GrabKey` na janela raiz, 4 variações (Caps/Num Lock); `BadAccess` = conflito | `x11rb` |
| Captura | `x11.rs` / `portal.rs` | X11: `GetImage` na raiz, em faixas; Wayland: portal `org.freedesktop.portal.Screenshot` | `x11rb`, `zbus`, `png` |
| Overlay | `overlay.rs` | janela do tamanho do monitor + `PutImage` do quadro BGRA | `x11rb` |
| Teclado/texto | `keysym.rs` | keycode → keysym (mapa core), Shift/Caps/AltGr, teclas mortas (´ ` ^ ~ ¨) | — |
| Bandeja | `tray.rs` | StatusNotifierItem (D-Bus) com menu | `ksni` (sem tokio) |
| Clipboard | `clipboard.rs` | PNG via `arboard` (X11 e `wlr-data-control`); recuo `wl-copy`/`xclip` | `arboard` |
| Gravação | `recorder.rs` | `ffmpeg -f x11grab … libx264`, parada com `q` no stdin | (processo externo) |
| Avisos | `portal.rs` | `org.freedesktop.Notifications` | `zbus` |
| Controle externo | `ipc.rs` | socket Unix `$XDG_RUNTIME_DIR/rustzoom.sock` (0600); `rustzoom --action …` | — |
| Início com a sessão | `mod.rs` | `~/.config/autostart/rustzoom.desktop` | — |
| Configuração | núcleo | `$XDG_CONFIG_HOME/RustZoom/settings.toml` (padrão `~/.config/RustZoom`) | — |

Todas as dependências são Rust puro: não há `libX11`, `libxcb`, `libdbus` nem GTK para instalar, e o binário compila com `cargo check --target x86_64-unknown-linux-gnu` em qualquer host. Elas só entram no build com `cfg(target_os = "linux")`.

## Laço de eventos

Um único thread principal faz `poll()` em dois descritores: o socket do X11 e um par de sockets usado como "despertador". A bandeja (`ksni`), o servidor IPC e a finalização da gravação rodam em threads próprios e mandam mensagens por um canal (`Waker::send` escreve 1 byte no despertador). O timeout do `poll` é o próximo prazo real: 16 ms durante animação de zoom, 250 ms com o temporizador visível, o fim do temporizador oculto, 2 s durante gravação (verifica se o ffmpeg morreu) ou infinito em repouso, ou seja, **zero CPU parado**.

Os eventos de movimento do mouse são aglutinados: o quadro só é renderizado e enviado depois que a fila do X11 esvazia.

## Formato de pixel (o bug "tela azul" do macOS)

O renderizador guarda **BGRA** pré-multiplicado. No Xorg/XWayland típico, o visual raiz é TrueColor de 24 bits, o `ZPixmap` usa 32 bpp com máscaras `R=0xFF0000 G=0x00FF00 B=0x0000FF`, e a ordem de bytes é LSBFirst. Cada pixel `0x00RRGGBB` fica em memória como **B, G, R, X**, o mesmo layout do renderizador. Nesse caso a captura e o `PutImage` não copiam nem trocam nada.

`pixels.rs` lê o layout real do servidor (`pixmap_formats`, máscaras do visual e `image_byte_order`) e converte qualquer outro layout de 32 bpp: servidor big-endian, máscaras RGB invertidas etc. Layouts de 16 bpp são recusados com uma mensagem clara. Há testes unitários com um pixel vermelho para cada variante, que também rodam no Windows e no macOS.

Verificação empírica no servidor real: `rustzoom --selftest-pixels` (ou `make selftest-linux`) desenha faixas vermelha/verde/azul/branca numa janela com `PutImage`, lê de volta com `GetImage` e compara os canais. Num container Debian com Xvfb a saída foi:

```text
layout: 32 bpp, R=0xff0000 G=0x00ff00 B=0x0000ff, LSBFirst (BGRX nativo)
  vermelho  esperado BGR [0, 0, 255] lido [0, 0, 255] OK
  ...
  bytes crus do servidor (vermelho): [00, 00, ff, ff]
```

O E2E (`scripts/test/linux-smoke.sh`) também confere as cores **na tela e nos arquivos**: o traço "red" sai `#E61E1E` (cor da paleta), o "green" `#14AA28` e o fundo `#3366CC` continua `#3366CC`. Com os canais trocados, esses valores seriam `#1E1EE6` e `#CC6633`.

## X11 × Wayland

| | X11 (Xorg) | Wayland (GNOME, KDE, Sway, Hyprland… via XWayland) |
|---|---|---|
| Atalhos globais | ✅ `GrabKey` | ⚠️ `GrabKey` só funciona com uma janela X11 em foco. **Use os atalhos do ambiente** chamando `rustzoom --action zoom` etc. |
| Captura | ✅ `GetImage` (imediato) | ✅ portal Screenshot (pode pedir permissão na 1.ª vez; ~100–500 ms). Escala HiDPI compensada (`crop_scaled`) |
| Overlay | ✅ override-redirect + `GrabKeyboard/GrabPointer` | ✅ janela normal com `_NET_WM_STATE_FULLSCREEN`+`ABOVE`; o compositor dá o foco |
| Clipboard | ✅ | ✅ (`wlr-data-control` ou seleção do XWayland, sincronizada pelo compositor) |
| Bandeja | ✅ com host SNI | ✅ com host SNI |
| Gravação | ✅ ffmpeg x11grab | 🗓️ x11grab não vê janelas Wayland; planejado: portal ScreenCast + PipeWire |
| Live Zoom | 🗓️ | 🗓️ |

Exemplo (GNOME): Configurações → Teclado → Atalhos personalizados → nome "RustZoom zoom", comando `rustzoom --action zoom`, atalho Ctrl+1. Ações: `zoom`, `draw`, `timer`, `snip`, `snip-save`, `record`, `record-region`, `show-timer`, `reload`, `quit` (`rustzoom --help`).

Atalhos globais pelo portal `GlobalShortcuts`, que existe no KDE 6 e no GNOME 48+, estão planejados. Assim o usuário não precisaria configurar os atalhos à mão.

## Bandeja

O `ksni` publica um StatusNotifierItem. Ele aparece no KDE, XFCE, Cinnamon, MATE, LXQt, Budgie, waybar e no GNOME com a extensão **AppIndicator and KStatusNotifierItem Support** (já vem no Ubuntu). Sem host SNI, o app registra um aviso, mostra uma notificação e continua funcionando pelos atalhos e por `--action`. Clique esquerdo no ícone abre o zoom; o menu lista as ações com seus atalhos, desabilita as planejadas e troca para "Parar gravação" durante a gravação, quando o ícone ganha o ponto vermelho.

## Limitações conhecidas

- **Live Zoom** (Ctrl+4): planejado. No X11 exigiria um compositor ou uma janela que se excluísse da própria captura. No Wayland, só o compositor pode fazer isso. Alternativas: a lupa do GNOME (Super+Alt+8) ou o zoom do KDE (Meta+=).
- **Gravação no Wayland**: planejada (portal ScreenCast/PipeWire).
- **HiDPI fracionário no Wayland**: o overlay é uma janela XWayland. Com escala fracionária, o compositor pode reescalar a janela e a imagem fica menos nítida.
- **Métodos de entrada (IBus/Fcitx)**: o texto usa o mapa de teclado core e uma tabela de teclas mortas do português. Composições de IME (CJK) não são suportadas na ferramenta de texto.
- **Desempenho**: o quadro é enviado com `PutImage` (cópia pelo socket). Em 4K a 60 Hz isso pode pesar durante a animação do zoom. MIT-SHM é a otimização planejada.
- **Multi-monitor**: o overlay cobre o monitor sob o ponteiro (RandR 1.5), como no Windows.
