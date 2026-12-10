# PROGRESS — RustZoom

Última atualização: 2026-12-10 (versão 0.1.0)

## Fases

| Fase | Estado | Observações |
|---|---|---|
| 1. Assessment | ✅ | Host identificado; `ZoomIt64.exe` 12.31 localizado em `C:\_code\ZoomIt` e analisado estaticamente; REA 7.1.0 + Ghidra 12.2 (JDK 25) instalados por usuário e análise headless feita; matriz criada |
| 2. Workspace Rust | ✅ | 3 crates, Makefile, `make.ps1`, scripts |
| 3. System tray Windows | ✅ | Testado |
| 4. Hotkeys | ✅ | Registro, conflitos, reconfiguração |
| 5. Zoom estático | ✅ | Testado (47 ms de ativação) |
| 6. Drawing | ✅ | Todas as ferramentas e texto testados |
| 7. Live Zoom | ✅ Windows | Magnification API |
| 8. Screenshot | ✅ | Clipboard, PNG, recorte |
| 9. Timer | ✅ | Testado |
| 10. Recording | ✅ Windows | MP4 1080p30; sem áudio |
| 11. macOS backend | 🟡 | Zoom, desenho, recorte, timer, menu bar, hotkeys, clipboard, permissões: **compila, não testado**. Live Zoom e gravação planejados |
| 11b. Linux backend | 🟡 | Bandeja SNI, atalhos X11, captura (X11/portal), overlay, zoom, desenho, recorte, clipboard, timer, gravação ffmpeg (X11), autostart, `--action` (Wayland). **E2E 27/27 em Xvfb** (container Debian aarch64) + pacotes `.tar.gz`/`.deb`; não testado num desktop real. Live Zoom planejado |
| 12. Configurações | ✅ Windows / 🟡 macOS | Janela nativa no Windows; TOML no macOS |
| 13. Testes | ✅ Windows / ⏳ macOS | 57 unitários + E2E 17/17 + performance |
| 14. Instaladores | ✅ Windows / 🟡 macOS | ZIP + instalador por usuário; script `.app`/DMG pronto, não executado |
| 15. Documentação | ✅ | pt-BR completa + 20 diagramas + relatórios |
| 16. Release | ✅ Windows | `make release` OK; checksums |

## Pendências

1. **Validar no Mac** (Apple Silicon): [roteiro](docs/testing/Testing.md#roteiro-de-validação-macos-a-executar-em-um-mac).
1. **Validar num desktop Linux real** (X11 e Wayland, GNOME e KDE): [roteiro](docs/testing/Testing.md#roteiro-de-validação-linux-desktop-real).
2. Testar multi-monitor e escalas de DPI diferentes no Windows.
3. Reduzir a CPU do zoom estático durante o pan (82% de um núcleo).
4. Reiniciar o Claude Code e usar o MCP do REA para confirmar as hipóteses de [REA_Ghidra_Investigation](reports/REA_Ghidra_Investigation.md).
5. Itens do [Roadmap](docs/Roadmap.md).

## Mudanças no host feitas durante o desenvolvimento

| Mudança | Reversão |
|---|---|
| Projeto movido de `C:\Users\cezar\_code\RustZoom` para a raiz do repositório `C:\_code\ZoomIt` (2026-12-10, a pedido do usuário) | — |
| `rustup target add aarch64-apple-darwin` (rust-std para o type-check cruzado) | `rustup target remove aarch64-apple-darwin` |
| `%APPDATA%\RustZoom\` (settings.toml, rustzoom.log) criado ao rodar o app | Apagar a pasta |
| Capturas de teste em `Imagens\RustZoom` e gravações em `Vídeos\RustZoom` | Apagar os arquivos `RustZoom_*`, se desejado |

| JDK 25, Ghidra 12.2 e REA 7.1.0 em `C:\Users\cezar\tools` (autorizado) | Apagar as pastas |
| `mcpServers.rea` em `~\.claude.json` e skill `reverse-engineer-anything` (autorizado) | Ver [REA.md](docs/reverse-engineering/REA.md#reversão) |

Nenhuma variável de ambiente global foi criada. O `ZoomIt64.exe` não foi modificado nem executado.
