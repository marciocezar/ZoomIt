# RustZoom

Ferramenta **pessoal e nativa** de zoom, anotação, captura, gravação e temporizador para apresentações técnicas, escrita em **Rust**.

- **Windows x86_64:** aplicativo de bandeja, testado.
- **macOS Apple Silicon:** aplicativo de barra de menus; o zoom já abre num Mac real, o restante ainda não foi validado.
- **Linux (X11; Wayland via XWayland):** aplicativo de bandeja; testado de ponta a ponta em Xvfb (container Debian), ainda não num desktop real.

> Implementação independente, inspirada nas funcionalidades documentadas do Sysinternals ZoomIt. **Não** é um produto Microsoft nem uma versão oficial do ZoomIt. Nenhum código, ícone ou recurso do ZoomIt foi copiado. Sem telemetria; nada é enviado para a internet.

| | Windows | macOS | Linux |
|---|---|---|---|
| Bandeja / barra de menus | ✅ | 🟡 | 🟡 StatusNotifierItem |
| Atalhos globais | ✅ | 🟡 | ✅ X11 (Xvfb) · Wayland: `rustzoom --action` |
| Zoom estático (Ctrl+1) | ✅ | 🟡 | ✅ (Xvfb) |
| Desenho, formas, texto, undo, quadros (Ctrl+2) | ✅ | 🟡 | ✅ caneta/cores/undo (Xvfb) · 🟡 resto |
| Temporizador (Ctrl+3) | ✅ | 🟡 | 🟡 |
| Live Zoom (Ctrl+4) | ✅ | ✅ ScreenCaptureKit | 🗓️ |
| Gravação MP4 (Ctrl+5 / Ctrl+Shift+5) | ✅ | 🗓️ | ✅ X11 com ffmpeg (Xvfb) · 🗓️ Wayland |
| Recorte → clipboard/PNG (Ctrl+6 / Ctrl+Shift+6) | ✅ | 🟡 | ✅ (Xvfb) |
| Preferências, iniciar com o sistema | ✅ | 🟡 | 🟡 TOML + autostart |
| OCR, DemoType, panorama, GIF | 🗓️ | 🗓️ | 🗓️ |

✅ implementado e testado (no Linux: em Xvfb) · 🟡 implementado, **não testado em hardware real** · 🗓️ planejado. Detalhes em [docs/analysis/ZoomIt_Feature_Matrix.md](docs/analysis/ZoomIt_Feature_Matrix.md).

## Início rápido (Windows)

```powershell
make doctor     # ou .\make.ps1 doctor
make build
make run        # ícone aparece na bandeja; Ctrl+1 para ampliar
```

Pacote instalável por usuário: `make package-windows` → `dist/RustZoom-0.1.0-windows-x86_64.zip` ([instalação](docs/development/Installation.md)).

## Início rápido (Linux)

```sh
make doctor           # sessão X11/Wayland, ffmpeg, bandeja, fontes
make install-linux    # compila e instala em ~/.local (AUTOSTART=1 para iniciar com a sessão)
rustzoom --help       # no Wayland: associe `rustzoom --action zoom` etc. aos atalhos do ambiente
```

Pacotes: `make package-linux` → `dist/RustZoom-0.1.0-linux-<arch>.tar.gz` e `.deb`. Sem Linux à mão: `make test-linux-docker` roda clippy, testes, E2E em Xvfb e os pacotes num container. Detalhes e limitações (Wayland, Live Zoom): [Linux_APIs](docs/linux/Linux_APIs.md).

## Números medidos (Windows 11, 1920×1080)

Executável de 1,3 MB · início em 207 ms · **0 ms de CPU** e 4 MB de memória privada em repouso · zoom em 47 ms · gravação 1080p a 30 fps · encerramento em 30 ms. Ver [Performance_Report](reports/Performance_Report.md).

## Estrutura

```text
crates/rustzoom-core     lógica portátil: sessão, zoom, anotações, timer, atalhos, preferências
crates/rustzoom-render   composição de pixels (tiny-skia), texto (ab_glyph), ícone, PNG
apps/rustzoom            binário: src/win (Win32/COM/Media Foundation), src/mac (AppKit/SCK), src/linux (X11/SNI/portais)
installers/              instalador Windows por usuário; Info.plist do macOS; .desktop e install.sh do Linux
scripts/                 setup, análise, build, testes, release
docs/                    documentação (pt-BR)
diagrams/                draw.io editáveis + PNG
reports/                 relatórios com evidências
```

## Documentação

| Para… | Leia |
|---|---|
| Usar | [Guia do usuário](docs/user-guide/RustZoom_User_Guide.md) · [Atalhos](docs/user-guide/RustZoom_Shortcuts.md) |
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
