# Ghidra

## O que é

O Ghidra é um framework de engenharia reversa de código aberto publicado pela NSA (github.com/NationalSecurityAgency/ghidra), escrito em Java. Ele:

- carrega executáveis (PE, ELF, Mach-O...), identifica funções e referências cruzadas;
- **desmonta** (código de máquina → assembly) e **descompila** (assembly → pseudo-C);
- permite renomear, comentar e anotar tipos, salvando tudo em um projeto;
- tem um modo *headless* (`analyzeHeadless`) para análises em lote e scripts (Java/Python).

## Estado neste projeto

| Item | Situação em 2026-12-10 |
|---|---|
| Ghidra | **12.2** (`ghidra_12.2_PUBLIC_20261016.zip`, release oficial `Ghidra_12.2_build`), em `C:\Users\cezar\tools\ghidra_12.2_PUBLIC` |
| SHA-256 do ZIP | `2c2cd776db3c1f6a097ba418922378ac3649cadd5e844a6f5f088ae628a7be67`, igual ao publicado na release |
| JDK | **Temurin 25.0.5.1+2** em `C:\Users\cezar\tools\jdk-25.0.5.1+2`. O Ghidra 12.2 exige **JDK 25** (`application.java.min=25`); o JDK 21 não basta |
| SHA-256 do JDK | `849d380ab0a64d9098e7d3a2de28beb73841c3b255c8284f019ccd8748c5eb5b`, igual ao da API da Adoptium |
| Variáveis globais | **Nenhuma** foi criada. `JAVA_HOME`/`GHIDRA_INSTALL_DIR` são definidos só no processo (script) e no registro MCP do REA |

Verificação: `make ghidra-check`. Ela só lê o sistema e encontra JDK e Ghidra em `%USERPROFILE%\tools`.

## Como foi instalado

1. Consultei as APIs oficiais: `api.github.com/repos/NationalSecurityAgency/ghidra/releases/latest` e `api.adoptium.net/v3/assets/latest/25/hotspot`.
2. Baixei os ZIPs para `%USERPROFILE%\tools\_downloads` e conferi o SHA-256 de cada um com o valor oficial.
3. Descompactei em `%USERPROFILE%\tools`, sem instalador e sem administrador.

**Reversão:** apagar `C:\Users\cezar\tools\ghidra_12.2_PUBLIC`, `jdk-25.0.5.1+2`, `ghidra_user` e `_downloads`.

## Particularidade: app Claude (MSIX)

Processos iniciados pelo app Claude Desktop têm `%APPDATA%` e `%LOCALAPPDATA%` virtualizados (armazenamento privado do pacote MSIX). Rodando a partir dele, o OSGi (Felix) do Ghidra falha com `The data file must be inside the data dir`. A solução é apontar as pastas do Ghidra para fora do AppData, apenas para o processo:

```bat
set "JAVA_HOME=C:\Users\cezar\tools\jdk-25.0.5.1+2"
set "JAVA_TOOL_OPTIONS=-Dapplication.settingsdir=C:\Users\cezar\tools\ghidra_user\settings -Dapplication.cachedir=C:\Users\cezar\tools\ghidra_user\cache -Djava.io.tmpdir=C:\Users\cezar\tools\ghidra_user\tmp"
```

Em um terminal comum (fora do app), basta definir `JAVA_HOME`.

## Uso sugerido (estudo, nunca cópia)

```bat
analyzeHeadless.bat <pasta-projeto> ZoomItStudy -import C:\_code\ZoomIt\ZoomIt64.exe -overwrite ^
  -scriptPath scripts\analysis\ghidra -postScript RzSummary.java
```

- O `-import` **lê** o executável e cria uma cópia no banco do projeto. O arquivo original não é alterado; confira pelo SHA-256 antes e depois.
- `scripts/analysis/ghidra/RzSummary.java` imprime **apenas contagens e nomes** (seções, número de funções, imports por DLL, referências a APIs de interesse). Não exporta código descompilado.
- Foco: referências cruzadas a `RegisterHotKey`, `MagSetFullscreenTransform` e `SetWindowDisplayAffinity`, para entender **a sequência de chamadas**, não o código.
- Registre as conclusões em `reports/REA_Ghidra_Investigation.md` como "evidência" ou "hipótese". **Nunca** cole pseudo-código descompilado no projeto.
