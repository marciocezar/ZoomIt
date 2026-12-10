# RustZoom 0.1.0 — referência rápida de atalhos

Legenda: ✅ implementado e testado · 🟡 implementado, não testado em hardware real · 🗓️ planejado (sem atalho ativo)

## Windows

### Atalhos globais (configuráveis)

| Atalho | Função | |
|---|---|---|
| Ctrl+1 | Zoom estático | ✅ |
| Ctrl+2 | Desenhar sem zoom (durante o Live Zoom: congelar e desenhar) | ✅ |
| Ctrl+3 | Temporizador (abrir / reabrir oculto) | ✅ |
| Ctrl+4 | Live Zoom liga/desliga | ✅ |
| Ctrl+5 | Gravar tela / parar | ✅ |
| Ctrl+Shift+5 | Gravar região | ✅ |
| Ctrl+6 | Recortar região → área de transferência | ✅ |
| Ctrl+Shift+6 | Recortar região → PNG | ✅ |
| (Ctrl+7) | DemoType | 🗓️ |
| (Ctrl+8) | Captura panorâmica | 🗓️ |

### No zoom (Ctrl+1)

| Tecla | Efeito |
|---|---|
| Mouse | Mover a região |
| Roda, ↑ ↓ | Aproximar / afastar |
| Clique esquerdo | Começar a desenhar |
| Ctrl+C / Ctrl+S | Copiar / salvar PNG |
| Esc, clique direito | Sair |

### Desenho

| Tecla | Efeito |
|---|---|
| Arrastar | Caneta |
| Shift+arrastar | Linha |
| Ctrl+arrastar | Retângulo |
| Tab (segurar)+arrastar | Elipse |
| Ctrl+Shift+arrastar | Seta |
| R G B Y O P / 1–8 | Cor (7 branco, 8 preto) |
| Shift+cor | Marca-texto |
| Roda, ↑ ↓ | Espessura |
| T | Texto (Enter = nova linha, Esc = confirmar, ↑ ↓ = tamanho) |
| D | Borracha |
| Ctrl+Z | Desfazer |
| E | Limpar tudo |
| W / K | Quadro branco / negro |
| Ctrl+C / Ctrl+S | Copiar / salvar PNG |
| Esc, clique direito | Sair do desenho |

### Live Zoom

| Tecla | Efeito |
|---|---|
| Ctrl+↑ / Ctrl+↓ | Nível |
| Ctrl+2 | Congelar e desenhar |
| Esc / Ctrl+4 | Sair |

### Temporizador

| Tecla | Efeito |
|---|---|
| Espaço | Pausar / continuar |
| ↑ ↓ | ±1 min |
| → ← | ±10 s |
| R | Reiniciar |
| H | Ocultar (continua contando) |
| Esc | Cancelar |

### Recorte

Arrastar = selecionar · soltar = concluir · Esc ou clique direito = cancelar.

## macOS (Apple Silicon)

No macOS, "Ctrl" é a tecla **Control** (⌃). Dentro do overlay, **Command (⌘)** também vale para ⌘Z, ⌘C e ⌘S.

| Atalho | Função | |
|---|---|---|
| ⌃1 | Zoom estático | 🟡 |
| ⌃2 | Desenhar sem zoom | 🟡 |
| ⌃3 | Temporizador | 🟡 |
| ⌃4 | Live Zoom | 🗓️ |
| ⌃5 / ⌃⇧5 | Gravar tela / região | 🗓️ |
| ⌃6 | Recortar → área de transferência | 🟡 |
| ⌃⇧6 | Recortar → PNG | 🟡 |

As teclas dentro do zoom, do desenho, do temporizador e do recorte são **as mesmas do Windows**, porque vêm do mesmo núcleo compartilhado (`rustzoom-core`). Na elipse, "Tab" é a tecla ⇥.

Atalhos do sistema a evitar ao personalizar: ⌘Espaço (Spotlight), ⌃←/→ e ⌃↑ (Mission Control), ⌘⇧3/4/5 (capturas do macOS), ⌃⌘Q (bloquear tela).
