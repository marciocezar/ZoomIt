# Roadmap

Diagrama: [roadmap](../diagrams/png/20-roadmap.png).

## 0.1.0 (atual)

Windows completo: bandeja, atalhos, zoom, Live Zoom, desenho, texto, captura, recorte, temporizador, gravação MP4, preferências, instalador por usuário. macOS: backend de barra de menus com zoom, desenho, recorte e temporizador (compila; aguarda validação em hardware).

## 0.2 — validação macOS

- [ ] Executar o [roteiro de testes macOS](testing/Testing.md#roteiro-de-validação-macos-a-executar-em-um-mac) em um Mac Apple Silicon e corrigir o que surgir.
- [ ] Gerar e testar `RustZoom.app`/DMG.
- [ ] Janela de Preferências nativa no macOS.

## 0.3 — desempenho e paridade

- [ ] Zoom estático com escala na GPU/GDI (meta: < 50% de um núcleo durante o pan).
- [ ] Gravação via Windows Graphics Capture (texturas D3D11 → SinkWriter).
- [ ] macOS: Live Zoom (SCStream + CALayer) e gravação (AVAssetWriter).
- [ ] Áudio do microfone na gravação (Windows: WASAPI; macOS: SCStream audio).

## 0.4 — novas funções

- [ ] OCR de região (Windows.Media.Ocr / Vision).
- [ ] DemoType (digitar texto pré-roteirizado).
- [ ] Captura panorâmica (rolagem + costura).
- [ ] Exportar GIF.
- [ ] Interface em inglês (`general.language`).

## Fora de escopo por enquanto

Webcam, editor de vídeo, atualização automática pela internet.
