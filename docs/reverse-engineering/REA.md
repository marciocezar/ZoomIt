# REA — Reverse Engineer Anything

## O que é

O REA (github.com/morluto/rea) é um conjunto de agentes e servidores MCP para conduzir engenharia reversa com assistentes de IA. Ele integra ferramentas como o Ghidra para que o assistente possa consultar funções, strings e referências de um binário. É distribuído pelo npm (`rea-agents`) e configurado com `npx rea-agents setup`.

Pontos importantes:

- O REA **não instala o Ghidra** sozinho. O Ghidra (e o JDK 25 exigido pelo Ghidra 12.2) precisa existir antes ([Ghidra.md](Ghidra.md)).
- `setup` **altera a configuração MCP do Claude Code**, uma mudança global no ambiente do usuário.

## Estado neste projeto

| Item | Situação em 2026-12-10 |
|---|---|
| Node.js | v26.13.0 |
| `rea-agents` | **7.1.0**, instalado em `C:\Users\cezar\tools\rea` (local, não global). Integridade `sha512-hUVnKHWF…obBkFg==`, igual à do registro npm. Repositório `github.com/morluto/rea` |
| Registro MCP | `mcpServers.rea` em `C:\Users\cezar\.claude.json`: `node …\tools\rea\node_modules\rea-agents\scripts\rea.mjs mcp`, com `env` `GHIDRA_INSTALL_DIR` e `JAVA_HOME` |
| Skill | `C:\Users\cezar\.claude\skills\reverse-engineer-anything` |
| Provedor | Ghidra 12.2 detectado como saudável pelo `rea setup` |

Verificação: `make rea-check`.

## Como foi instalado

1. Inspeção: `npm view rea-agents …` (repositório, mantenedor, `bin`, ausência de `preinstall`/`postinstall`) e `npm pack` para ler o `README` e o `mcp.json`.
2. **Por que não `npx`:** com o app Claude (MSIX), o cache do `npx` fica no armazenamento privado do pacote. O próprio `rea setup` recusa registrar um launcher nesse local, porque outros clientes não o enxergariam. Por isso instalei em pasta real:
   ```powershell
   npm install --prefix C:\Users\cezar\tools\rea rea-agents@7.1.0
   ```
3. Plano em modo de simulação, sem aplicar nada:
   ```powershell
   $env:GHIDRA_INSTALL_DIR='C:\Users\cezar\tools\ghidra_12.2_PUBLIC'; $env:JAVA_HOME='C:\Users\cezar\tools\jdk-25.0.5.1+2'
   node C:\Users\cezar\tools\rea\node_modules\rea-agents\scripts\rea.mjs setup --client claude-code --dry-run
   ```
   Ações planejadas: `configure_client:claude_code` (`.claude.json`, com backup) e `install_skill:claude_code`.
4. Aplicação: o mesmo comando com `--yes`, resultando em `status: ready`. Comparei `.claude.json` antes e depois: a **única** diferença é a chave nova `mcpServers`.

O servidor MCP só aparece para o Claude Code depois de reiniciar o cliente.

## Reversão

1. Remover a chave `mcpServers.rea` de `C:\Users\cezar\.claude.json` (ou restaurar o backup criado pelo setup).
2. Apagar `C:\Users\cezar\.claude\skills\reverse-engineer-anything`.
3. Apagar `C:\Users\cezar\tools\rea`.
