# Requisitos — RustZoom 0.1.0

Rastreabilidade: cada requisito aponta para o estado real em [ZoomIt_Feature_Matrix](../analysis/ZoomIt_Feature_Matrix.md).

## Funcionais

| ID | Requisito | Windows | macOS |
|---|---|---|---|
| RF-01 | Executar em segundo plano com ícone na bandeja/barra de menus | ✅ | 🟡 |
| RF-02 | Atalhos globais configuráveis, com detecção de conflito | ✅ | 🟡 |
| RF-03 | Zoom estático centrado no cursor, com navegação e nível ajustável | ✅ | 🟡 |
| RF-04 | Live Zoom sem congelar e sem captura recursiva | ✅ | 🗓️ |
| RF-05 | Desenho com caneta, linha, retângulo, elipse, seta, marca-texto, texto, borracha, cores e espessura | ✅ | 🟡 |
| RF-06 | Desfazer, limpar, quadro branco/negro | ✅ | 🟡 |
| RF-07 | Copiar/salvar a tela exibida; recorte de região | ✅ | 🟡 |
| RF-08 | Temporizador com pausa, ajuste, ocultar/reabrir e aviso | ✅ | 🟡 |
| RF-09 | Gravação MP4 de monitor e região, com indicador visível | ✅ | 🗓️ |
| RF-10 | Preferências persistentes por usuário | ✅ | 🟡 |
| RF-11 | Inicialização automática opcional | ✅ | 🟡 |
| RF-12 | Instância única | ✅ | 🟡 (menu bar; sem mutex dedicado) |
| RF-13 | Tela Sobre com aviso de independência | ✅ | 🟡 |
| RF-14 | OCR, DemoType, panorama, GIF | 🗓️ | 🗓️ |

## Não funcionais

| ID | Requisito | Meta (definida após a 1ª medição) | Medido (Windows) |
|---|---|---|---|
| RNF-01 | CPU em repouso | 0 ms em 10 s | 0 ms ✅ |
| RNF-02 | Memória privada em repouso | ≤ 10 MB | 4,0 MB ✅ |
| RNF-03 | Inicialização (até input idle) | ≤ 500 ms | 207 ms ✅ |
| RNF-04 | Ativação do zoom | ≤ 100 ms | 47 ms (mediana) ✅ |
| RNF-05 | Gravação 1080p | 30 fps sem perda | 30,0 fps ✅ |
| RNF-06 | Encerramento | ≤ 1 s, sem processos órfãos | 30 ms, 0 órfãos ✅ |
| RNF-07 | Zoom estático durante o pan | < 50% de um núcleo | 82% ❌ (otimização no roadmap) |
| RNF-08 | Sem rede, sem telemetria | 0 conexões | sem dependência de rede no código ✅ |
| RNF-09 | Sem administrador | `asInvoker` | ✅ |
| RNF-10 | Tamanho do executável | ≤ 5 MB | 1,3 MB ✅ |
