# Relatório — performance

## Objetivo

Medir objetivamente o consumo e a latência do RustZoom 0.1.0 no Windows e definir metas a partir dessas primeiras medições.

## Ambiente

Windows 11 Education 10.0.26300, 8 processadores lógicos, tela 1920×1080, build release (`target/release/rustzoom.exe`, 1 329 664 bytes). Data: 2026-12-10 11:19.

## Ferramenta e comando

```powershell
powershell -ExecutionPolicy Bypass -File scripts\test\windows-perf.ps1
```

Metodologia: [docs/performance/Performance.md](../docs/performance/Performance.md). Dados brutos: [evidence/windows/perf_results.json](evidence/windows/perf_results.json).

## Resultados

| Métrica | Valor medido |
|---|---|
| Inicialização até *input idle* | **207 ms** (uma execução anterior: 281 ms) |
| CPU em repouso (10 s) | **0 ms** (0%) |
| Memória em repouso | working set 14,4 MB · **privada 4,0 MB** |
| Threads / handles em repouso | 4 / 203 |
| Latência de ativação do zoom (Ctrl+1 → overlay visível) | amostras 71, 49, 44, 43, 47 ms · **mediana 47 ms** (inclui ≈30 ms da injeção de teclas) |
| Zoom estático, mouse em movimento (5 s) | 82,1% de um núcleo (10,3% do total) · privada 28,1 MB |
| Live Zoom, mouse em movimento (5 s) | **0,6% de um núcleo** · privada 6,7 MB |
| FPS do Live Zoom | renderizado pelo DWM na taxa do monitor; o app só atualiza o centro a cada 16 ms (não há FPS próprio) |
| Gravação 1080p, mouse em movimento (6 s) | 70,2% de um núcleo (8,8% do total) · privada 148,4 MB |
| Quadros gravados | 189 em 6,3 s → **30,0 fps efetivos** (alvo 30) |
| Repouso após o uso (5 s) | 0 ms de CPU · privada 18,6 MB |
| Encerramento (WM_CLOSE → saída) | **30 ms**, código 0 |
| Processos órfãos | 0 |
| Uso de GPU | **não medido** |

## Análise

- **Repouso**: atende ao objetivo principal: nenhum consumo de CPU e poucos MB.
- **Zoom estático**: o custo vem do reescalonamento bilinear de 1920×1080 em CPU a cada evento de mouse. Funciona com fluidez, mas é o ponto mais caro. Meta da 0.3: < 50% de um núcleo (ver [Evolution_Guide](../docs/development/Evolution_Guide.md)).
- **Gravação**: a memória privada (≈148 MB) inclui buffers do codificador H.264 e da fila do SinkWriter; após a gravação, a memória privada voltou a 18,6 MB, ou seja, os buffers foram liberados. A CPU vem principalmente do `BitBlt` + conversão; a migração para Windows Graphics Capture deve reduzi-la.
- **Após o uso**: a memória privada sobe de 4 para 18,6 MB (DIB de captura reutilizável, fontes carregadas e alocador). O crescimento entre muitos usos repetidos **não foi medido**: falta um teste de longa duração para descartar vazamentos.

## Metas (definidas a partir destas medições)

Ver [Requirements — não funcionais](../docs/requirements/Requirements.md#não-funcionais).

## Limitações

Uma máquina, um monitor, execuções únicas (sem estatística entre execuções); GPU não medida; macOS não medido; ZoomIt não medido para comparação.

## Próximas ações

Teste de longa duração (100 ciclos de zoom/gravação) para vazamentos; coletar os contadores "GPU Engine"; repetir no Mac.
