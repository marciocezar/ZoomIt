# Relatório — testes macOS

## Estado: **NENHUM TESTE EXECUTADO EM MAC**

Não havia um Mac disponível durante o desenvolvimento da 0.1.0. Nenhuma funcionalidade macOS deve ser considerada validada.

O que foi verificado fora do Mac:

- O código comum (`rustzoom-core`, `rustzoom-render`) passa nos 57 testes unitários no Windows. Esse código é **idêntico** no macOS, mas os testes ainda precisam ser rodados lá.
- O backend macOS passa por `cargo check` e `clippy` para `aarch64-apple-darwin` ([macOS_Build_Report](macOS_Build_Report.md)).

## Roteiro a executar

Ver [docs/testing/Testing.md — roteiro macOS](../docs/testing/Testing.md#roteiro-de-validação-macos-a-executar-em-um-mac). Preencha a tabela:

| # | Verificação | Resultado | Evidência |
|---|---|---|---|
| 1 | `make test` | — | |
| 2 | `make package-macos` (`.app`, `codesign --verify`, DMG) | — | |
| 3 | Ícone na barra de menus, sem Dock | — | |
| 4 | Pedido de Gravação de Tela no 1º Control+1 | — | |
| 5 | Zoom nítido em Retina; roda/setas | — | |
| 6 | Desenho: formas, cores, texto com acentos, ⌘Z, E, W/K | — | |
| 7 | ⌘C (clipboard) e ⌘S (PNG) | — | |
| 8 | Control+6 / Control+Shift+6 | — | |
| 9 | Temporizador: Espaço, ↑↓, H, reabrir, Esc, som | — | |
| 10 | Monitor externo / escala diferente | — | |
| 11 | Permissões…, Iniciar no login, Recarregar, Encerrar | — | |
| 12 | Suspender/retomar, troca de resolução | — | |
| 13 | CPU/memória em repouso (Monitor de Atividade) | — | |

## Ambiente a registrar

Modelo do Mac, versão do macOS, Xcode CLT, rustc, monitores e escalas.
