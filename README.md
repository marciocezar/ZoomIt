# XoomIt

Ferramenta **pessoal e nativa** de zoom, anotação, captura, gravação e temporizador para apresentações técnicas, escrita em **Rust**.

- **Windows x86_64:** aplicativo de bandeja, testado.
- **macOS Apple Silicon:** aplicativo de barra de menus, testado.
- **Linux (X11; Wayland via XWayland):** aplicativo de bandeja, testado (desktop e E2E automatizado em Xvfb).

> Implementação independente, inspirada nas funcionalidades documentadas do Sysinternals ZoomIt. **Não** é um produto Microsoft nem uma versão oficial do ZoomIt. Nenhum código, ícone ou recurso do ZoomIt foi copiado. Sem telemetria; nada é enviado para a internet.

| | Windows | macOS | Linux |
|---|---|---|---|
| Bandeja / barra de menus | ✅ | ✅ | ✅ StatusNotifierItem |
| Atalhos globais | ✅ | ✅ | ✅ X11 · Wayland: `xoomit --action` |
| Zoom estático (Ctrl+1) | ✅ | ✅ | ✅ |
| Desenho, formas, texto, undo, quadros (Ctrl+2) | ✅ | ✅ | ✅ |
| Temporizador (Ctrl+3) | ✅ | ✅ | ✅ |
| Live Zoom (Ctrl+4) | ✅ | ✅ ScreenCaptureKit | 🗓️ |
| Gravação MP4 (Ctrl+5 / Ctrl+Shift+5) | ✅ | 🗓️ | ✅ X11 com ffmpeg · 🗓️ Wayland |
| Recorte → clipboard/PNG (Ctrl+6 / Ctrl+Shift+6) | ✅ | ✅ | ✅ |
| Preferências, iniciar com o sistema | ✅ | ✅ TOML | ✅ TOML + autostart |
| OCR, DemoType, panorama, GIF | 🗓️ | 🗓️ | 🗓️ |

✅ implementado e testado (Windows, Mac e desktop Linux reais em 2026-12-11; Linux também por E2E automatizado em Xvfb) · 🗓️ planejado. Detalhes em [docs/analysis/ZoomIt_Feature_Matrix.md](docs/analysis/ZoomIt_Feature_Matrix.md).

## Download

<!-- downloads:start -->
| Sistema | Pacote | Versão | Tamanho | Gerado em |
|---|---|---|---|---|
| Windows | [XoomIt-windows-x86_64.zip](https://github.com/marciocezar/ZoomIt/raw/main/downloads/XoomIt-windows-x86_64.zip) · x86_64 (ZIP com instalador por usuário) | 0.2.0 | 628 KB | 2026-12-11 |
| macOS | [XoomIt-macos-arm64.dmg](https://github.com/marciocezar/ZoomIt/raw/main/downloads/XoomIt-macos-arm64.dmg) · Apple Silicon (DMG) | 0.2.0 | 1.1 MB | 2026-12-11 |
| Linux | [XoomIt-linux-x86_64.tar.gz](https://github.com/marciocezar/ZoomIt/raw/main/downloads/XoomIt-linux-x86_64.tar.gz) · x86_64 (tar.gz, instala em ~/.local) | 0.2.0 | 2.3 MB | 2026-12-11 |
| Linux | [xoomit_amd64.deb](https://github.com/marciocezar/ZoomIt/raw/main/downloads/xoomit_amd64.deb) · x86_64 (Debian/Ubuntu .deb) | 0.2.0 | 1.6 MB | 2026-12-11 |
| Linux | [XoomIt-linux-aarch64.tar.gz](https://github.com/marciocezar/ZoomIt/raw/main/downloads/XoomIt-linux-aarch64.tar.gz) · ARM64 (tar.gz, instala em ~/.local) | 0.2.0 | 2.2 MB | 2026-12-11 |
| Linux | [xoomit_arm64.deb](https://github.com/marciocezar/ZoomIt/raw/main/downloads/xoomit_arm64.deb) · ARM64 (Debian/Ubuntu .deb) | 0.2.0 | 1.5 MB | 2026-12-11 |

Todos os pacotes, checksums e instruções: [downloads/](downloads/README.md).
<!-- downloads:end -->

## Início rápido (Windows)

```powershell
make doctor     # ou .\make.ps1 doctor
make build
make run        # ícone aparece na bandeja; Ctrl+1 para ampliar
```

Pacote instalável por usuário: `make package-windows` → `dist/XoomIt-<versão>-windows-x86_64.zip` ([instalação](docs/development/Installation.md)).

## Início rápido (macOS)

```sh
make setup-macos      # rustfmt, clippy, target aarch64-apple-darwin
make doctor
make install-macos    # compila, assina e instala em /Applications (RESET=1 zera a permissão de Gravação de Tela)
```

Pacote: `make package-macos` → `.app`, ZIP e DMG em `dist/`. Permissões: [Permissões macOS](docs/macos/Permissions.md).

## Início rápido (Linux)

```sh
make setup-linux DEPS=1  # rustfmt/clippy + pacotes do sistema (apt, dnf ou pacman; usa sudo)
make doctor           # sessão X11/Wayland, ffmpeg, bandeja, fontes
make install-linux    # compila e instala em ~/.local (AUTOSTART=1 para iniciar com a sessão)
xoomit --help       # no Wayland: associe `xoomit --action zoom` etc. aos atalhos do ambiente
```

Pacotes: `make package-linux` → `dist/XoomIt-<versão>-linux-<arch>.tar.gz` e `.deb`. Sem Linux à mão: `make test-linux-docker` roda clippy, testes, E2E em Xvfb e os pacotes num container. Detalhes e limitações (Wayland, Live Zoom): [Linux_APIs](docs/linux/Linux_APIs.md).

## Nova versão para download

```sh
make publish VERSION=0.3.0        # no Mac: pacotes macOS + Linux (x86_64 e ARM64 via Docker)
```

```powershell
git pull; make publish VERSION=0.3.0   # no Windows: acrescenta o pacote do Windows (ou .\make.ps1 publish -NewVersion 0.3.0)
```

O `publish` troca a versão em todos os arquivos, gera os pacotes do host, copia para [downloads/](downloads/README.md) com nomes fixos, atualiza a tabela acima e faz commit, tag `v<versão>` e push. `NO_PUSH=1` só faz o commit; `make set-version VERSION=x.y.z` só troca a versão.

## Números medidos (Windows 11, 1920×1080)

Executável de 1,3 MB · início em 207 ms · **0 ms de CPU** e 4 MB de memória privada em repouso · zoom em 47 ms · gravação 1080p a 30 fps · encerramento em 30 ms. Ver [Performance_Report](reports/Performance_Report.md).

## Estrutura

```text
crates/xoomit-core     lógica portátil: sessão, zoom, anotações, timer, atalhos, preferências
crates/xoomit-render   composição de pixels (tiny-skia), texto (ab_glyph), ícone, PNG
apps/xoomit            binário: src/win (Win32/COM/Media Foundation), src/mac (AppKit/SCK), src/linux (X11/SNI/portais)
installers/              instalador Windows por usuário; Info.plist do macOS; .desktop e install.sh do Linux
scripts/                 setup, análise, build, testes, release
docs/                    documentação (pt-BR)
diagrams/                draw.io editáveis + PNG
reports/                 relatórios com evidências
```

## Documentação

| Para… | Leia |
|---|---|
| Usar | [Guia do usuário](docs/user-guide/XoomIt_User_Guide.md) · [Atalhos](docs/user-guide/XoomIt_Shortcuts.md) |
| Entender a arquitetura | [Arquitetura](docs/architecture/Software_Architecture.md) · [Guia do código Rust](docs/architecture/Rust_Code_Guide.md) · [Fundamentos](docs/architecture/Fundamentos_Sistemas.md) |
| APIs de cada SO | [Windows](docs/windows/Windows_APIs.md) · [macOS](docs/macos/macOS_APIs.md) · [Permissões macOS](docs/macos/Permissions.md) · [Linux](docs/linux/Linux_APIs.md) |
| Cada funcionalidade | [docs/features/](docs/features/Zoom.md) |
| Engenharia reversa | [Fundamentos](docs/reverse-engineering/Fundamentos_Engenharia_Reversa.md) · [Ghidra](docs/reverse-engineering/Ghidra.md) · [REA](docs/reverse-engineering/REA.md) |
| Desenvolver | [Setup Windows](docs/development/Setup_Windows.md) · [Setup macOS](docs/development/Setup_macOS.md) · [Setup Linux](docs/development/Setup_Linux.md) · [Build/Debug/Release](docs/development/Build_Debug_Release.md) · [Makefile](docs/development/Makefile.md) · [Evolução](docs/development/Evolution_Guide.md) |
| Testar | [Testes](docs/testing/Testing.md) · [Performance](docs/performance/Performance.md) · [Solução de problemas](docs/troubleshooting/Troubleshooting.md) |
| Planejamento | [Requisitos](docs/requirements/Requirements.md) · [Roadmap](docs/Roadmap.md) · [PROGRESS](PROGRESS.md) · [CHANGELOG](CHANGELOG.md) |
| Diagramas | [diagrams/](diagrams/README.md) |
| Relatórios | [reports/](reports/README.md) |

## Licença

MIT. Veja [LICENSE](LICENSE).
