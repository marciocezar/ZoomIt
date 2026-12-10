# Instalação e desinstalação

## Windows (por usuário, sem administrador)

Pacote: `dist/RustZoom-0.1.0-windows-x86_64.zip` (gerado por `make package-windows`), com `rustzoom.exe`, `install.ps1`, `uninstall.ps1`, `README.txt` e `LICENSE.txt`.

```powershell
Expand-Archive RustZoom-0.1.0-windows-x86_64.zip RustZoom
cd RustZoom
powershell -ExecutionPolicy Bypass -File install.ps1            # Menu Iniciar
powershell -ExecutionPolicy Bypass -File install.ps1 -Autostart -Desktop -Launch
```

| Opção | Efeito |
|---|---|
| `-InstallDir <pasta>` | Padrão: `%LOCALAPPDATA%\Programs\RustZoom` |
| `-Desktop` | Atalho na área de trabalho |
| `-Autostart` | Iniciar com o Windows (HKCU\…\Run) |
| `-NoStartMenu` | Sem atalho no Menu Iniciar |
| `-NoRegister` | Não cria a entrada em Configurações › Aplicativos |
| `-Launch` | Abre o RustZoom ao terminar |

O instalador **não** cria serviço, não pede administrador e não altera nada fora do perfil do usuário. Reinstalar por cima atualiza: a instância em execução daquela pasta é fechada antes da cópia.

**Uso portátil:** basta executar `rustzoom.exe` de qualquer pasta.

### Desinstalar

Configurações › Aplicativos › RustZoom › Desinstalar, ou:

```powershell
powershell -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\Programs\RustZoom\uninstall.ps1"
# -RemoveSettings também apaga %APPDATA%\RustZoom (preferências e log)
```

O desinstalador:
- remove apenas os arquivos que o instalador criou;
- remove só os atalhos que apontam para essa instalação;
- remove o valor Run apenas se for dessa instalação.

Capturas e gravações do usuário **nunca** são apagadas.

## macOS

```sh
make package-macos            # dist/RustZoom.app, .zip e .dmg
open dist/RustZoom-0.1.0-macos-arm64.dmg   # arraste RustZoom para Aplicativos
```

Desinstalar: encerre o app pelo menu, apague `/Applications/RustZoom.app` e, se quiser, `~/Library/Application Support/RustZoom`. Para remover a decisão de permissão: `tccutil reset ScreenCapture dev.rustzoom.RustZoom`.

> O empacotamento macOS **não foi executado** (requer um Mac).
