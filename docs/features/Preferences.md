# Preferências

**Estado:** Windows ✅ (janela nativa) · macOS 🟡 (TOML + recarregar)

## Onde ficam

| SO | Arquivo |
|---|---|
| Windows | `%APPDATA%\RustZoom\settings.toml` (+ `rustzoom.log`) |
| macOS | `~/Library/Application Support/RustZoom/settings.toml` |

Não exige administrador. Todo campo tem padrão: um arquivo parcial ou antigo continua válido. Se o TOML estiver inválido, o app usa os padrões, avisa e **não** sobrescreve o arquivo.

## Windows: janela de Preferências

Bandeja › **Configurações…**: atalhos (controles de captura de tecla), zoom inicial, passo, animação, nível/atualização do Live Zoom, cor, espessura, fonte (diálogo do sistema), tamanho do texto, minutos/segundos e som do temporizador, pastas, fps e cursor da gravação, iniciar com o Windows. O botão **Abrir settings.toml** abre o arquivo no Bloco de Notas para opções avançadas. **OK** valida, salva atomicamente e re-registra os atalhos.

## macOS

Menu › **Preferências… (settings.toml)** abre o arquivo no TextEdit; depois, **Recarregar preferências**.

## Referência completa

```toml
[hotkeys]          # ver Hotkeys.md
zoom = "Ctrl+1"
draw = "Ctrl+2"
timer = "Ctrl+3"
live_zoom = "Ctrl+4"
record = "Ctrl+5"
record_region = "Ctrl+Shift+5"
snip = "Ctrl+6"
snip_save = "Ctrl+Shift+6"

[zoom]
initial_level = 2.0      # 1.0–32.0
step = 1.25              # fator por passo da roda
animate = true
animation_ms = 160
live_initial_level = 2.0
live_refresh_ms = 16     # maior = menos CPU no Live Zoom

[draw]
color = "red"            # red|green|blue|yellow|orange|pink|white|black ou #RRGGBB
width = 5.0
font_family = "Segoe UI" # macOS: "Helvetica"
font_file = ""           # caminho .ttf/.otf (prioridade sobre a família)
font_size = 36.0

[capture]
directory = ""           # vazio = <Imagens>/RustZoom

[recording]
directory = ""           # vazio = <Vídeos>/RustZoom
fps = 30
capture_cursor = true
bitrate_kbps = 8000

[timer]
minutes = 10
seconds = 0
play_sound = true
sound_file = ""          # .wav; vazio = som do sistema

[general]
start_with_os = false
language = "pt-BR"       # única interface implementada
theme = "system"         # reservado: segue o tema do SO
```

Valores fora da faixa são corrigidos por `Settings::sanitize()`: níveis 1–32, passo 1,05–3, animação ≤ 2000 ms, atualização do Live Zoom 8–200 ms, espessura 1–80, fonte 8–300, fps 1–60, bitrate 500–100000 kbit/s, temporizador ≤ 99:59, cor inválida → vermelho.

**Idioma e tema:** a interface 0.1.0 é só em pt-BR, e janelas e menus seguem o tema do sistema. Os campos existem para evolução futura e estão documentados como tal.
