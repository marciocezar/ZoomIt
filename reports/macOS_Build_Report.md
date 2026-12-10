# Relatório — build macOS

## Objetivo

Registrar o estado de compilação do backend macOS (Apple Silicon).

## Ambiente

**Não houve acesso a um Mac.** Todas as verificações foram feitas no host Windows com o target `aarch64-apple-darwin` (instalado via `rustup target add aarch64-apple-darwin`; reversível com `rustup target remove aarch64-apple-darwin`).

## Comandos e resultados

| Comando | Resultado | O que prova |
|---|---|---|
| `cargo check -p rustzoom --target aarch64-apple-darwin` | ✅ sem erros | Tipos, assinaturas de `objc2`/`objc2-app-kit`, `define_class!` e FFI corretos para o compilador |
| `cargo clippy -p rustzoom --target aarch64-apple-darwin -- -D warnings` | ✅ 0 avisos | Código sem avisos de lint |
| Linkagem / `cargo build --target aarch64-apple-darwin` | ❌ não executado | Exige o linker e os SDKs da Apple (Xcode CLT) |
| `make package-macos` | ❌ não executado | Exige `iconutil`, `codesign` e `hdiutil` |

Crates no grafo (macOS, dependências normais): 59.

## O que **não** está provado

- Que o binário linka contra AppKit, ScreenCaptureKit, Carbon e ServiceManagement.
- Que os seletores Objective-C chamados via `msg_send!` existem com as assinaturas usadas em runtime.
- Que os blocos de completion do ScreenCaptureKit são chamados como esperado.
- Comportamento de permissões (TCC), Retina e multi-monitor.

## Próximas ações (em um Mac Apple Silicon)

```sh
make doctor && make setup-macos
make test
make build-macos
make package-macos
```

Registre aqui a saída, as versões (macOS, Xcode, rustc) e quaisquer correções; depois siga o [macOS_Test_Report](macOS_Test_Report.md).
