# Setup do ambiente — macOS Apple Silicon

> Este guia descreve o procedimento esperado. **Ele ainda não foi executado em um Mac**; registre o resultado em `reports/macOS_Build_Report.md` na primeira execução.

Diretório do projeto no Mac: `/Users/marcio/_learn/RustZoom`. Clone o repositório para lá:

```sh
git clone git@github.com:marciocezar/ZoomIt.git /Users/marcio/_learn/RustZoom
```

## Requisitos

| Ferramenta | Obrigatória | Como obter |
|---|---|---|
| macOS 13+ (14+ recomendado: `SCScreenshotManager`) em Apple Silicon | sim | — |
| Xcode Command Line Tools | sim | `xcode-select --install` |
| Rust (rustup) | sim | https://rustup.rs |
| Homebrew | não | https://brew.sh |
| draw.io Desktop | não | para `make diagrams` |

## Passos

```sh
cd /Users/marcio/_learn/RustZoom
make doctor         # diagnóstico (só leitura)
make setup-macos    # rustfmt, clippy, target aarch64-apple-darwin
make test           # núcleo + render (devem passar como no Windows)
make build-macos
make run            # roda o binário solto; o Terminal recebe a permissão de Gravação de Tela
make package-macos  # dist/RustZoom.app (+ .zip e .dmg)
```

Depois de instalar o `RustZoom.app` em `/Applications`, conceda a permissão Gravação de Tela ao **RustZoom** (veja [Permissões](../macos/Permissions.md)).

## Assinatura: os quatro níveis

| Nível | Como | Uso |
|---|---|---|
| Build de desenvolvimento | `cargo run` / `target/.../rustzoom` | Testes rápidos; a permissão de tela vai para o Terminal |
| Assinado localmente (ad hoc) | `make package-macos` (padrão `SIGN_IDENTITY=-`) | Uso pessoal neste Mac |
| Distribuível | `SIGN_IDENTITY="Developer ID Application: ..." make package-macos` | Outros Macs; exige conta Apple Developer |
| Notarizado | adicionalmente `NOTARY_PROFILE=<perfil> make package-macos` (`notarytool` + `stapler`) | Abre sem avisos do Gatekeeper |

**Não** desative o Gatekeeper (`spctl --master-disable`). Para abrir um build ad hoc em outro Mac, use clique direito › Abrir, ou Ajustes › Privacidade e Segurança › "Abrir Mesmo Assim".
