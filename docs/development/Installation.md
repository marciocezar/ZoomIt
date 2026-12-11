# Instalação e desinstalação

Pacotes prontos de todas as plataformas: [downloads/](../../downloads/README.md) (links também no README). Para publicar uma versão nova: `make publish VERSION=x.y.z` em cada sistema (o Mac gera macOS e Linux; o Windows acrescenta o pacote do Windows).

## Windows (por usuário, sem administrador)

Pacote: `dist/XoomIt-0.1.0-windows-x86_64.zip` (gerado por `make package-windows`), com `xoomit.exe`, `install.ps1`, `uninstall.ps1`, `README.txt` e `LICENSE.txt`.

```powershell
Expand-Archive XoomIt-0.1.0-windows-x86_64.zip XoomIt
cd XoomIt
powershell -ExecutionPolicy Bypass -File install.ps1            # Menu Iniciar
powershell -ExecutionPolicy Bypass -File install.ps1 -Autostart -Desktop -Launch
```

| Opção | Efeito |
|---|---|
| `-InstallDir <pasta>` | Padrão: `%LOCALAPPDATA%\Programs\XoomIt` |
| `-Desktop` | Atalho na área de trabalho |
| `-Autostart` | Iniciar com o Windows (HKCU\…\Run) |
| `-NoStartMenu` | Sem atalho no Menu Iniciar |
| `-NoRegister` | Não cria a entrada em Configurações › Aplicativos |
| `-Launch` | Abre o XoomIt ao terminar |

O instalador **não** cria serviço, não pede administrador e não altera nada fora do perfil do usuário. Reinstalar por cima atualiza: a instância em execução daquela pasta é fechada antes da cópia.

**Uso portátil:** basta executar `xoomit.exe` de qualquer pasta.

### Desinstalar

Configurações › Aplicativos › XoomIt › Desinstalar, ou:

```powershell
powershell -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\Programs\XoomIt\uninstall.ps1"
# -RemoveSettings também apaga %APPDATA%\XoomIt (preferências e log)
```

O desinstalador:
- remove apenas os arquivos que o instalador criou;
- remove só os atalhos que apontam para essa instalação;
- remove o valor Run apenas se for dessa instalação.

Capturas e gravações do usuário **nunca** são apagadas.

## macOS

```sh
make package-macos            # dist/XoomIt.app, .zip e .dmg
open dist/XoomIt-0.1.0-macos-arm64.dmg   # arraste XoomIt para Aplicativos
```

Desinstalar: encerre o app pelo menu, apague `/Applications/XoomIt.app` e, se quiser, `~/Library/Application Support/XoomIt`. Para remover a decisão de permissão: `tccutil reset ScreenCapture dev.xoomit.XoomIt`.

O pacote não é notarizado: na primeira abertura de um DMG baixado, use Ajustes › Privacidade e Segurança › "Abrir mesmo assim" ou `xattr -dr com.apple.quarantine /Applications/XoomIt.app`.

## Linux

Por usuário, sem sudo (binário em `~/.local/bin`, atalho no menu de aplicativos, ícones):

```sh
make install-linux                 # do código-fonte; AUTOSTART=1 inicia com a sessão
# ou, a partir do pacote:
tar xzf XoomIt-0.1.0-linux-x86_64.tar.gz
sh XoomIt-0.1.0-linux-x86_64/install.sh [--autostart]
```

Debian/Ubuntu: `sudo apt install ./xoomit_0.1.0_amd64.deb` (instala em `/usr/bin`).

Opcionais: `ffmpeg` (gravação), `xclip`/`wl-clipboard` (recuo do clipboard) e, no GNOME, a extensão
"AppIndicator and KStatusNotifierItem Support" para o ícone da bandeja.

**Wayland:** associe nos atalhos do ambiente (GNOME: Configurações › Teclado › Atalhos personalizados)
`xoomit --action zoom`, `--action draw`, `--action snip`, `--action timer` etc. Veja `xoomit --help`.

### Desinstalar

```sh
make uninstall-linux               # PURGE=1 apaga também ~/.config/XoomIt
# ou: sh XoomIt-0.1.0-linux-x86_64/uninstall.sh [--purge]
```

Capturas (`~/Imagens/XoomIt`) e gravações (`~/Vídeos/XoomIt`) nunca são apagadas.

> O pacote e a instalação foram testados num container Debian 12 (aarch64); ainda não num desktop real.
