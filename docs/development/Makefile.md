# Makefile e wrappers

O `Makefile` funciona no Windows (GNU Make; as receitas rodam no PowerShell 64-bit), no macOS e no Linux (`/bin/sh`). Sem GNU Make no Windows, `.\make.ps1 <alvo>` oferece os mesmos alvos.

| Alvo | Host | O que faz de verdade |
|---|---|---|
| `help` | ambos | Lista os alvos |
| `doctor` | ambos | `doctor-windows`, `doctor-macos` ou `doctor-linux`, conforme o host |
| `doctor-windows` | Windows | `scripts/setup/doctor-windows.ps1`: SO, Rust, MSVC, SDK, ferramentas, referência. Sai com 1 se faltar algo obrigatório |
| `doctor-macos` | macOS | `scripts/setup/doctor-macos.sh` |
| `doctor-linux` | Linux | `scripts/setup/doctor-linux.sh`: sessão X11/Wayland, cargo, linker, ffmpeg, bandeja, fontes |
| `setup-windows` / `setup-macos` | respectivo | Componentes/targets do rustup; só explica como instalar o resto |
| `setup-linux` | Linux | `scripts/setup/setup-linux.sh`: rustfmt/clippy e o comando dos pacotes do sistema; `DEPS=1` instala os pacotes (apt/dnf/pacman, com sudo) |
| `reference-info` | Windows | Hash, versão, assinatura e `dumpbin` do `ZoomIt64.exe` → `reports/reference/` (`ZOOMIT=` muda o caminho) |
| `rea-check` / `ghidra-check` | Windows | Detecção somente leitura; sai com 1 se ausente |
| `build` | ambos | `cargo build --release --workspace` |
| `build-windows` | Windows | Build com `--target x86_64-pc-windows-msvc` |
| `build-macos` | macOS | Build com `--target aarch64-apple-darwin` |
| `build-linux` | Linux | `cargo build --release --workspace` |
| `check-macos` | ambos | `cargo check` + `clippy -D warnings` para aarch64-apple-darwin (**não** linka nem executa) |
| `check-linux` | qualquer | `cargo check` + `clippy -D warnings` para `LINUX_TARGET` (padrão x86_64-unknown-linux-gnu; **não** linka nem executa) |
| `test-linux-docker` | qualquer com Docker | Container Debian: clippy, testes, build, E2E em Xvfb, `.tar.gz`/`.deb` e instalação por usuário |
| `run` | ambos | `cargo run --release -p xoomit` |
| `test` | ambos | `cargo test --workspace` |
| `smoke-windows` | Windows | Teste E2E (move o mouse e o teclado) |
| `smoke-linux` | Linux | E2E num Xvfb próprio (`scripts/test/linux-smoke.sh`); não toca na sua sessão |
| `selftest-linux` | Linux | `xoomit --selftest-pixels`: confere R/G/B no servidor X atual |
| `lint` | ambos | `cargo clippy --workspace --all-targets -- -D warnings` |
| `fmt` / `fmt-check` | ambos | rustfmt |
| `package-windows` | Windows | ZIP com exe e instalador por usuário |
| `package-macos` | macOS | `.app` + `.icns` + codesign + ZIP + DMG (+ notarização opcional) |
| `package-linux` | Linux | `dist/XoomIt-<v>-linux-<arch>.tar.gz` (binário, .desktop, ícones, install.sh) e `.deb` se houver `dpkg-deb` |
| `install-linux` / `uninstall-linux` | Linux | Instala em `~/.local` (sem sudo; `AUTOSTART=1`) / remove (`PURGE=1` apaga `~/.config/XoomIt`) |
| `set-version` | qualquer | `VERSION=x.y.z`: troca a versão em `Cargo.toml`/`Cargo.lock`, `Makefile`, `make.ps1`, recursos do `.exe` (`xoomit.rc`, manifest), padrões dos scripts de pacote e abre a seção no CHANGELOG |
| `publish` | qualquer | `VERSION=x.y.z`: `set-version` + pacotes do host (Windows: ZIP · macOS: DMG · Linux: tar.gz/.deb; fora do Linux, também Linux x86_64/ARM64 via Docker) → `downloads/` com nomes fixos, `downloads/manifest.json`, `SHA256SUMS.txt`, tabela do README, commit, tag `v<versão>` e push. `NO_PUSH=1` não envia; `NO_LINUX=1` pula o Docker |
| `package-linux-docker` | qualquer com Docker | Pacote Linux em container Debian 12 (`PLATFORM=linux/amd64` padrão ou `linux/arm64`) |
| `release` | ambos | fmt-check + lint + test + package do host + checksums |
| `checksums` | ambos | `dist/SHA256SUMS.txt` |
| `docs` | ambos | `cargo doc` + verificação de links e PNGs (`scripts/build/check_docs.py`) |
| `diagrams` | ambos | Valida o XML e exporta `diagrams/drawio/*.drawio` → `diagrams/png/` |
| `icons` | ambos | Regera os ícones |
| `clean` | ambos | `cargo clean` + `dist/` |

Alvos que exigem outro sistema **falham** com uma mensagem clara (ex.: `make package-macos` no Windows → "Este alvo exige um Mac"). Nenhum alvo apenas imprime sucesso.
