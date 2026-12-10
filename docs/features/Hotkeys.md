# Atalhos globais (Hotkeys)

**Estado:** Windows ✅ · macOS 🟡

## Padrões

| Função | Windows | macOS | Estado |
|---|---|---|---|
| Zoom | Ctrl+1 | Control+1 | ✅ / 🟡 |
| Desenhar | Ctrl+2 | Control+2 | ✅ / 🟡 |
| Temporizador | Ctrl+3 | Control+3 | ✅ / 🟡 |
| Live Zoom | Ctrl+4 | — | ✅ / 🗓️ |
| Gravar tela | Ctrl+5 | — | ✅ / 🗓️ |
| Gravar região | Ctrl+Shift+5 | — | ✅ / 🗓️ |
| Recortar (copiar) | Ctrl+6 | Control+6 | ✅ / 🟡 |
| Recortar (salvar) | Ctrl+Shift+6 | Control+Shift+6 | ✅ / 🟡 |
| DemoType | (Ctrl+7, reservado) | — | 🗓️ não registrado |
| Panorama | (Ctrl+8, reservado) | — | 🗓️ não registrado |

Funções planejadas **não registram** atalho, para não "roubar" teclas sem fazer nada.

## Sintaxe (settings.toml)

```toml
[hotkeys]
zoom = "Ctrl+1"
draw = "Ctrl+Alt+D"
snip = ""            # vazio = desativado
```

Modificadores: `Ctrl`/`Control`, `Shift`, `Alt`/`Option`, `Win`/`Cmd`/`Meta`/`Super`. Teclas: `A`–`Z`, `0`–`9`, `F1`–`F24`, `Up`, `Down`, `Left`, `Right`, `Space`, `Esc`, `PrintScreen`. **É obrigatório ao menos um modificador**, para evitar capturar teclas comuns.

## Conflitos

1. **Internos** (o mesmo atalho para duas funções): detectados por `HotkeySettings::resolve()` antes do registro; a segunda é ignorada e o usuário é avisado.
2. **Com outros programas ou o sistema**: o SO recusa o registro (`RegisterHotKey` falha / `eventHotKeyExistsErr`). O RustZoom avisa e **não** tenta forçar.

No macOS, evite Control+←/→ (Mission Control, trocar de Space), Command+Space (Spotlight), Command+Shift+3/4/5 (capturas do sistema) e Control+Command+Q.

## Ciclo de vida

- Registrados na inicialização e re-registrados ao salvar as Preferências (desregistra tudo → registra o novo conjunto).
- Desregistrados ao encerrar.
- Windows: `MOD_NOREPEAT`, para que segurar a tecla não repita a ação.

## Teclados internacionais

O registro usa **códigos de tecla virtuais** (Windows VK / macOS `kVK_ANSI_*`), não caracteres. Em ABNT2 ou AZERTY, "Ctrl+1" é a tecla física do 1 da linha numérica. No macOS, as teclas de letras seguem a posição ANSI.

Diagrama: [hotkeys](../../diagrams/png/11-hotkeys-globais.png).
