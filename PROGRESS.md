# PROGRESS — XoomIt

Última atualização: 2026-12-11 (versão 0.1.0)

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
| 11. macOS backend | ✅ | Zoom, Live Zoom (ScreenCaptureKit), desenho, recorte, timer, menu bar, hotkeys, clipboard, permissões: testado num Mac real (2026-12-11). Gravação planejada |
| 11b. Linux backend | ✅ | Bandeja SNI, atalhos X11, captura (X11/portal), overlay, zoom, desenho, recorte, clipboard, timer, gravação ffmpeg (X11), autostart, `--action` (Wayland). **E2E 27/27 em Xvfb** (container Debian aarch64) + pacotes `.tar.gz`/`.deb`; testado num desktop real (2026-12-11). Live Zoom e gravação no Wayland planejados |
| 12. Configurações | ✅ | Janela nativa no Windows; TOML no macOS e no Linux |
| 13. Testes | ✅ | Unitários + E2E Windows 17/17 e Linux 27/27 (Xvfb) + performance; validação manual no Mac e no desktop Linux |
| 14. Instaladores | ✅ | Windows: ZIP + instalador por usuário · macOS: `make install-macos`, `.app`/ZIP/DMG · Linux: `.tar.gz`/`.deb`, `make install-linux` |
| 15. Documentação | ✅ | pt-BR completa + 20 diagramas + relatórios |
| 16. Release | ✅ Windows | `make release` OK; checksums |

## Pendências

1. Gravação MP4 no macOS e no Wayland; Live Zoom no Linux.
2. Testar multi-monitor e escalas de DPI diferentes no Windows.
3. Reduzir a CPU do zoom estático durante o pan (82% de um núcleo).
4. Reiniciar o Claude Code e usar o MCP do REA para confirmar as hipóteses de [REA_Ghidra_Investigation](reports/REA_Ghidra_Investigation.md).
5. Itens do [Roadmap](docs/Roadmap.md).

## Mudanças no host feitas durante o desenvolvimento

| Mudança | Reversão |
|---|---|
| Projeto movido de `C:\Users\cezar\_code\XoomIt` para a raiz do repositório `C:\_code\ZoomIt` (2026-12-10, a pedido do usuário) | — |
| `rustup target add aarch64-apple-darwin` (rust-std para o type-check cruzado) | `rustup target remove aarch64-apple-darwin` |
| `%APPDATA%\XoomIt\` (settings.toml, xoomit.log) criado ao rodar o app | Apagar a pasta |
| Capturas de teste em `Imagens\XoomIt` e gravações em `Vídeos\XoomIt` | Apagar os arquivos `XoomIt_*`, se desejado |

| JDK 25, Ghidra 12.2 e REA 7.1.0 em `C:\Users\cezar\tools` (autorizado) | Apagar as pastas |
| `mcpServers.rea` em `~\.claude.json` e skill `reverse-engineer-anything` (autorizado) | Ver [REA.md](docs/reverse-engineering/REA.md#reversão) |

Nenhuma variável de ambiente global foi criada. O `ZoomIt64.exe` não foi modificado nem executado.
