# Makefile e wrappers

O `Makefile` funciona no Windows (GNU Make; as receitas rodam no PowerShell 64-bit) e no macOS (`/bin/sh`). Sem GNU Make no Windows, `.\make.ps1 <alvo>` oferece os mesmos alvos.

| Alvo | Host | O que faz de verdade |
|---|---|---|
| `help` | ambos | Lista os alvos |
| `doctor` | ambos | `doctor-windows` ou `doctor-macos`, conforme o host |
| `doctor-windows` | Windows | `scripts/setup/doctor-windows.ps1`: SO, Rust, MSVC, SDK, ferramentas, referência. Sai com 1 se faltar algo obrigatório |
| `doctor-macos` | macOS | `scripts/setup/doctor-macos.sh` |
| `setup-windows` / `setup-macos` | respectivo | Componentes/targets do rustup; só explica como instalar o resto |
| `reference-info` | Windows | Hash, versão, assinatura e `dumpbin` do `ZoomIt64.exe` → `reports/reference/` (`ZOOMIT=` muda o caminho) |
| `rea-check` / `ghidra-check` | Windows | Detecção somente leitura; sai com 1 se ausente |
| `build` | ambos | `cargo build --release --workspace` |
| `build-windows` | Windows | Build com `--target x86_64-pc-windows-msvc` |
| `build-macos` | macOS | Build com `--target aarch64-apple-darwin` |
| `check-macos` | ambos | `cargo check` + `clippy -D warnings` para aarch64-apple-darwin (**não** linka nem executa) |
| `run` | ambos | `cargo run --release -p rustzoom` |
| `test` | ambos | `cargo test --workspace` |
| `smoke-windows` | Windows | Teste E2E (move o mouse e o teclado) |
| `lint` | ambos | `cargo clippy --workspace --all-targets -- -D warnings` |
| `fmt` / `fmt-check` | ambos | rustfmt |
| `package-windows` | Windows | ZIP com exe e instalador por usuário |
| `package-macos` | macOS | `.app` + `.icns` + codesign + ZIP + DMG (+ notarização opcional) |
| `release` | ambos | fmt-check + lint + test + package do host + checksums |
| `checksums` | ambos | `dist/SHA256SUMS.txt` |
| `docs` | ambos | `cargo doc` + verificação de links e PNGs (`scripts/build/check_docs.py`) |
| `diagrams` | ambos | Valida o XML e exporta `diagrams/drawio/*.drawio` → `diagrams/png/` |
| `icons` | ambos | Regera os ícones |
| `clean` | ambos | `cargo clean` + `dist/` |

Alvos que exigem outro sistema **falham** com uma mensagem clara (ex.: `make package-macos` no Windows → "Este alvo exige um Mac"). Nenhum alvo apenas imprime sucesso.
