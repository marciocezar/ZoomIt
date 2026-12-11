# Setup do ambiente — Linux

> Validado num container Debian 12 (aarch64) com Xvfb (`make test-linux-docker`). Ainda **não** foi executado num desktop Linux real. Registre o resultado em `reports/Linux_Test_Report.md` na primeira execução ([roteiro](../testing/Testing.md#roteiro-de-validação-linux-desktop-real)).

## Requisitos

| Ferramenta | Obrigatória | Debian/Ubuntu | Fedora | Arch |
|---|---|---|---|---|
| Rust (rustup) | sim | https://rustup.rs | idem | idem |
| Linker C (`cc`) | sim | `build-essential` | `gcc` | `base-devel` |
| Sessão X11 ou Wayland com XWayland | para rodar | — | — | — |
| ffmpeg com libx264 | gravação | `ffmpeg` | `ffmpeg` (RPM Fusion) | `ffmpeg` |
| fontconfig (`fc-match`) | recomendada | `fontconfig` | `fontconfig` | `fontconfig` |
| xdg-utils | recomendada | `xdg-utils` | `xdg-utils` | `xdg-utils` |
| Host de bandeja (GNOME) | recomendada | `gnome-shell-extension-appindicator` | `gnome-shell-extension-appindicator` | `gnome-shell-extension-appindicator` |

**Não** é preciso instalar `libx11-dev`, `libxcb-dev`, `libdbus-1-dev` nem GTK: as dependências (`x11rb`, `zbus`, `ksni`, `arboard`) são Rust puro.

## Passos

```sh
make setup-linux      # rustfmt e clippy; mostra os pacotes do sistema (DEPS=1 instala, com sudo)
make doctor           # diagnóstico (só leitura)
make test             # núcleo, render e unitários do backend Linux
make check-linux      # clippy -D warnings no alvo Linux
make run              # roda o binário solto (Ctrl+1 para ampliar)
make selftest-linux   # confere R/G/B no servidor X atual
make smoke-linux      # E2E num Xvfb próprio (apt install xvfb xdotool xclip imagemagick dbus ffmpeg)
make install-linux    # instala em ~/.local
```

## De outro sistema (Mac/Windows)

- `rustup target add x86_64-unknown-linux-gnu && make check-linux`: só verificação de tipos e clippy; não linka nem executa.
- `make test-linux-docker`: build, testes, E2E em Xvfb e pacotes num container `rust:1-bookworm`. Num Mac Apple Silicon o container é aarch64.

## Wayland

O XoomIt roda como cliente X11 via XWayland. Atalhos globais pelo X11 não funcionam com janelas Wayland em foco. Configure nos atalhos do ambiente: `xoomit --action zoom`, `draw`, `timer`, `snip`, `snip-save`, `show-timer`, `reload` e `quit`. Limitações completas em [Linux_APIs](../linux/Linux_APIs.md#x11--wayland).
