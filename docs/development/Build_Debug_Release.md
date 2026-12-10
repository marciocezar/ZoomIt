# Build, debug e release

## Comandos

| Objetivo | Comando |
|---|---|
| Build de desenvolvimento | `cargo build` |
| Build otimizado | `make build` (`cargo build --release --workspace`) |
| Executar | `make run` |
| Testes | `make test` |
| Lint (avisos = erro) | `make lint` |
| Formatação | `make fmt` / `make fmt-check` |
| Type-check do backend macOS no Windows | `make check-macos` |
| Ícones | `make icons` (gera `assets/icons/*` a partir do desenho vetorial) |
| Pacote | `make package-windows` / `make package-macos` |
| Release completa | `make release` = fmt-check + lint + test + package + checksums |

Ver [Makefile](Makefile.md).

## Debug

- **Log:** `%APPDATA%\RustZoom\rustzoom.log` registra a inicialização, os atalhos registrados ou em conflito, gravações (quadros, duração) e erros.
- **Console:** em build *debug*, o executável usa o subsistema console (`windows_subsystem` só vale em release), então `println!`/pânicos aparecem no terminal.
- **Depurador:** abra `target\debug\rustzoom.exe` no Visual Studio (Arquivo › Abrir › Projeto/Solução) ou use o VS Code com a extensão CodeLLDB/cppvsdbg.
- **Overlay "preso":** se o overlay travar durante uma depuração, Esc ou clique direito saem. Em último caso, finalize `rustzoom.exe` no Gerenciador de Tarefas. O overlay não altera nada no sistema.
- **Instância única:** feche a instância da bandeja antes de rodar outra (`taskkill /IM rustzoom.exe`).

## Versão

A versão aparece em três lugares que precisam ser mantidos juntos:

1. `Cargo.toml` → `[workspace.package] version`
2. `apps/rustzoom/resources/rustzoom.rc` → `FILEVERSION`, `PRODUCTVERSION` e as strings
3. `Makefile`/`make.ps1` → `VERSION`

`package-windows.ps1` aborta se a versão do executável for diferente da versão do pacote.

## Release

1. Atualize a versão (acima) e o `CHANGELOG.md`.
2. `make release` no Windows e `make release` no Mac.
3. Junte os pacotes em `dist/` e rode `make checksums`.
4. Registre o resultado em `reports/Release_Report.md`.
