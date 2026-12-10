# Temporizador (Break Timer)

**Atalho padrão:** Ctrl+3 · **Estado:** Windows ✅ · macOS 🟡

## Uso

Ctrl+3 abre uma tela cheia com a contagem regressiva sobre a tela capturada esmaecida (no macOS sem permissão de captura, o fundo é liso). Duração padrão: 10:00 (`timer.minutes`, `timer.seconds`).

| Tecla | Efeito |
|---|---|
| Espaço | Pausa / continua |
| R | Reinicia |
| ↑ / ↓ | +1 min / −1 min |
| → / ← | +10 s / −10 s |
| H | **Oculta**: o temporizador continua contando |
| Ctrl+3 (oculto) | Reabre o mesmo temporizador |
| Esc | Cancela |

Também dá para reabrir pela bandeja/menu: **Mostrar temporizador**.

Ao terminar: a tela mostra "00:00", o som toca (opcional: `timer.play_sound`, arquivo .wav em `timer.sound_file`) e, se estiver oculto, aparece uma notificação.

## Implementação sem espera ativa

`BreakTimer` guarda um **prazo** (`Instant`), não um contador:

```text
restante = prazo − agora        (pausado: restante congelado)
```

- Visível: a janela é redesenhada a cada 250 ms (`TIMER_CLOCK`), só enquanto aberta.
- Oculto: **um único** temporizador do SO (`SetTimer` / `NSTimer`) é agendado para o prazo. Nenhuma CPU é usada até lá.
- `format_mmss` arredonda **para cima** (com 59,2 s restantes, mostra 01:00 → 00:59 sem "pular"), até 99:59.

Testes: `timer::tests` (pausa, ajuste, limites, formatação, expiração) e E2E (abrir, H, reabrir, Esc). Diagrama: [timer](../../diagrams/png/14-timer.png).
