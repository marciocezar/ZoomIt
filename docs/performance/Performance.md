# Performance: metodologia

Resultados: [Performance_Report](../../reports/Performance_Report.md) · metas: [Requirements](../requirements/Requirements.md#não-funcionais).

## Como medir (Windows)

```powershell
taskkill /IM rustzoom.exe            # o script exige uma instância nova
cargo build --release -p rustzoom
powershell -ExecutionPolicy Bypass -File scripts\test\windows-perf.ps1
# saída: reports\evidence\windows\perf_results.json
```

O script:

1. inicia o executável e mede o tempo até `WaitForInputIdle`;
2. mede a CPU (`TotalProcessorTime`) e a memória (working set, privada) em 10 s de repouso;
3. mede 5× a latência do Ctrl+1 até a janela `RustZoomOverlay` ficar visível (amostragem a cada 2 ms; inclui ≈30 ms da própria injeção de teclas);
4. mede a CPU em 5 s de zoom estático e de Live Zoom, com o mouse em movimento contínuo (60 Hz);
5. grava 6 s com o mouse em movimento e lê do log os quadros efetivamente gravados;
6. mede a memória 3 s após o uso;
7. envia `WM_CLOSE` à janela principal e mede o tempo até o processo terminar, conferindo se restou algum processo.

Percentuais "de um núcleo" = tempo de CPU ÷ tempo de parede. "Total" divide também pelo número de processadores lógicos.

## Princípios de projeto

- Repouso sem trabalho: nenhum timer periódico, nenhuma thread ativa.
- Captura só sob demanda; o Live Zoom delega ao DWM.
- Cache da camada base no render; redesenho só quando a `Session` pede (`Response::redraw`).
- Buffers do overlay liberados ao fechar.

## Não medido nesta versão

- **Uso de GPU:** os contadores "GPU Engine" por processo não foram coletados. O app não usa a GPU diretamente; o DWM (Live Zoom) e o codificador H.264 por hardware podem usá-la.
- **macOS:** nenhuma medição (sem Mac disponível).
