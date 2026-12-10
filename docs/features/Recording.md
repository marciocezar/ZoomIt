# Gravação de tela (Recording)

**Atalhos:** Ctrl+5 (tela) · Ctrl+Shift+5 (região) · **Estado:** Windows ✅ · macOS 🗓️ planejado

## Uso

- **Ctrl+5** inicia a gravação do monitor sob o cursor. Ctrl+5 de novo (ou **Parar gravação** no menu da bandeja) encerra.
- **Ctrl+Shift+5** abre a seleção de região; a gravação começa ao soltar o mouse.
- Durante a gravação:
  - um indicador **● REC mm:ss · Ctrl+5 para parar** aparece no topo da tela. Ele é **excluído do vídeo** com `WDA_EXCLUDEFROMCAPTURE`;
  - o ícone da bandeja fica com um ponto vermelho;
  - o Live Zoom e o desenho continuam disponíveis e aparecem no vídeo.
- Ao terminar, um balão mostra o caminho do arquivo.

Arquivo: `<Vídeos>/RustZoom/RustZoom_Rec_AAAA-MM-DD_HH-MM-SS.mp4` (`recording.directory`).

## Implementação

```text
thread "rustzoom-recorder"
  MFStartup
  IMFSinkWriter ← MFCreateSinkWriterFromURL(.mp4, MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS)
     saída: H.264, bitrate = recording.bitrate_kbps (8000), fps = recording.fps (30)
     entrada: RGB32, stride positivo (top-down)
  loop a cada 1/fps:
     ScreenGrabber.grab(cursor = recording.capture_cursor)  (BitBlt)
     IMFSample(tempo, duração) → WriteSample
  Finalize  ← sempre, inclusive ao sair do app (stop_and_wait)
```

Dimensões são arredondadas para números pares (exigência do H.264). O ritmo usa um relógio de parede: se a captura atrasar, o próximo quadro é agendado a partir do tempo real, sem acumular atraso.

## Resultados medidos

- 189 quadros em 6,3 s = **30 fps efetivos** a 1920×1080, com ≈70% de um núcleo.
- O quadro extraído do MP4 (`apps/rustzoom/examples/mp4_frame.rs`) foi conferido: orientação, cores e cursor corretos, e indicador REC ausente.

## Privacidade

Só começa por ação explícita; o indicador é sempre visível; nada é enviado à rede.

## Limitações e próximos passos

- Sem áudio (microfone/sistema).
- A captura é GDI; migrar para **Windows Graphics Capture** reduziria a CPU.
- Sem GIF (roadmap).

Diagrama: [gravação](../../diagrams/png/15-gravacao.png).
