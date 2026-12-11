# Downloads do XoomIt

Gerado por `make publish VERSION=<versão>` (`scripts/release/release.py`). Não edite à mão.
Cada sistema gera os próprios pacotes; o Mac gera também os de Linux (via Docker).

| Sistema | Pacote | Versão | Tamanho | Gerado em |
|---|---|---|---|---|
| Windows | [XoomIt-windows-x86_64.zip](XoomIt-windows-x86_64.zip) · x86_64 (ZIP com instalador por usuário) | 0.2.0 | 628 KB | 2026-12-11 |
| macOS | [XoomIt-macos-arm64.dmg](XoomIt-macos-arm64.dmg) · Apple Silicon (DMG) | 0.2.0 | 1.1 MB | 2026-12-11 |
| Linux | [XoomIt-linux-x86_64.tar.gz](XoomIt-linux-x86_64.tar.gz) · x86_64 (tar.gz, instala em ~/.local) | 0.2.0 | 2.3 MB | 2026-12-11 |
| Linux | [xoomit_amd64.deb](xoomit_amd64.deb) · x86_64 (Debian/Ubuntu .deb) | 0.2.0 | 1.6 MB | 2026-12-11 |
| Linux | [XoomIt-linux-aarch64.tar.gz](XoomIt-linux-aarch64.tar.gz) · ARM64 (tar.gz, instala em ~/.local) | 0.2.0 | 2.2 MB | 2026-12-11 |
| Linux | [xoomit_arm64.deb](xoomit_arm64.deb) · ARM64 (Debian/Ubuntu .deb) | 0.2.0 | 1.5 MB | 2026-12-11 |

Conferir a integridade: `shasum -a 256 -c SHA256SUMS.txt` (macOS/Linux) ou
`Get-FileHash <arquivo> -Algorithm SHA256` (Windows) e compare com [SHA256SUMS.txt](SHA256SUMS.txt).
Versões anteriores: tags `v<versão>` do git.

## Instalar

**Windows:** extraia o ZIP e rode `powershell -ExecutionPolicy Bypass -File install.ps1` (por usuário,
sem administrador; `-Autostart` inicia com o Windows). Ou execute `xoomit.exe` direto.

**macOS (Apple Silicon):** abra o DMG e arraste o XoomIt para Aplicativos. O pacote não é notarizado:
na primeira abertura, use Ajustes › Privacidade e Segurança › "Abrir mesmo assim", ou rode
`xattr -dr com.apple.quarantine /Applications/XoomIt.app`. Depois conceda a Gravação de Tela.

**Linux:** `tar xzf XoomIt-linux-<arch>.tar.gz && sh XoomIt-*/install.sh` (instala em `~/.local`,
sem sudo; `--autostart` inicia com a sessão). Debian/Ubuntu: `sudo apt install ./xoomit_<arch>.deb`.
Compilado em Debian 12 (glibc 2.36): roda em Debian 12+, Ubuntu 22.10+ e equivalentes.

Detalhes: [Instalação](../docs/development/Installation.md).
