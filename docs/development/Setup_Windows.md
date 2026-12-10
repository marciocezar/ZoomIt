# Setup do ambiente — Windows x86_64

## Requisitos

| Ferramenta | Versão usada | Obrigatória | Como obter |
|---|---|---|---|
| Windows | 11 (10.0.26300) | sim (10 2004+ para excluir o REC da captura) | — |
| Rust (rustup, stable) | 1.99.1 | sim | https://rustup.rs |
| Visual Studio Build Tools (MSVC + Windows SDK) | VS 18, MSVC 14.51, SDK 10.0.26100 | sim | `winget install Microsoft.VisualStudio.2022.BuildTools` com a carga "Desenvolvimento para desktop com C++" |
| Git | 2.56 | recomendado | `winget install Git.Git` |
| GNU Make | 4.4.1 (Chocolatey) | opcional | sem Make, use `.\make.ps1 <alvo>` |
| Python | 3.x | opcional (`make docs`) | — |
| draw.io Desktop | — | opcional (`make diagrams`) | `winget install JGraph.Draw` |

## Passos

```powershell
cd C:\_code\ZoomIt   # raiz do repositório (git@github.com:marciocezar/ZoomIt.git)
make doctor          # ou .\make.ps1 doctor — só lê o ambiente
make setup-windows   # adiciona rustfmt/clippy ao rustup do usuário
make build
make run
```

`setup-windows.ps1 -WithMacTarget` também instala o `rust-std` de `aarch64-apple-darwin` para o type-check cruzado (`make check-macos`). É reversível com `rustup target remove aarch64-apple-darwin`.

## WSL2

O diretório `/mnt/c/_code/ZoomIt` é o **mesmo** checkout físico. Não clone de novo. O app é Win32, então compile e rode pelo Windows (PowerShell). No WSL só faz sentido rodar `cargo test -p rustzoom-core -p rustzoom-render` (núcleo portável) com um `CARGO_TARGET_DIR` separado, como `~/.cache/rustzoom-target`, para não disputar a pasta `target/` com o Windows.

## Observação sobre o Make do Chocolatey

O `make.exe` do Chocolatey é 32-bit. O Makefile detecta isso (`PROCESSOR_ARCHITEW6432`) e usa o PowerShell 64-bit via `Sysnative`. Sem isso, `ProgramFiles` apontaria para `Program Files (x86)` e ferramentas como dumpbin e draw.io não seriam encontradas.
