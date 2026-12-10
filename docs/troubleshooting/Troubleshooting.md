# Solução de problemas

## Windows

| Sintoma | Causa provável | Solução |
|---|---|---|
| Não vejo o ícone | Está no menu "^" de ícones ocultos | Arraste-o para a barra |
| "Atalho … já usado" ao iniciar | Outro programa (ex.: ZoomIt, Snagit, drivers de vídeo) registrou a mesma combinação | Feche o outro programa ou mude o atalho em Configurações. A função continua no menu |
| "O RustZoom já está em execução" | Instância única | Use o ícone existente ou finalize o `rustzoom.exe` |
| Zoom borrado em monitor com escala | Executável sem o manifest (build alterado) | Use o build oficial; o manifest declara PerMonitorV2 |
| Live Zoom não amplia | Magnification bloqueada (ex.: sessão remota antiga) ou outra lupa ativa | Feche a Lupa do Windows; veja o log |
| Esc não funciona em outros programas | O Live Zoom está ativo (reserva o Esc) | Ctrl+4 para sair do Live Zoom |
| Gravação falha | Codificador H.264 indisponível (Windows N sem Media Feature Pack) | Instale o Media Feature Pack; veja `rustzoom.log` |
| Vídeo sem som | Áudio não implementado na 0.1.0 | — |
| Marca-texto quase invisível | Modo Multiply sobre fundo escuro | Use cor clara ou a caneta normal |
| Capturas não aparecem em Imagens | A pasta Imagens foi redirecionada (OneDrive) | O RustZoom segue o redirecionamento; use "Abrir pasta de capturas" |
| `settings.toml` inválido | Erro de sintaxe | O app usa os padrões e avisa; corrija o arquivo ou apague-o (é recriado) |
| `make` não acha dumpbin/draw.io | PowerShell 32-bit | Use o Makefile atual (já força 64-bit) ou `.\make.ps1` |
| `.ps1` "não pode ser carregado" | Política de execução | `powershell -ExecutionPolicy Bypass -File <script>` |
| Compilação: `link.exe` não encontrado | Falta o MSVC | Instale Build Tools com C++ (`make doctor`) |
| Compilação falha com "acesso negado" em `rustzoom.exe` | O app está rodando | Saia pelo menu da bandeja ou rode `taskkill /IM rustzoom.exe` |

## macOS (previsto; não validado em hardware)

| Sintoma | Causa provável | Solução |
|---|---|---|
| Zoom mostra só o papel de parede / alerta "Captura indisponível" | Sem permissão de Gravação de Tela | Menu › Permissões… › Abrir Ajustes; ative e reabra o app |
| Permissão concedida mas sem efeito | A permissão foi para o Terminal (build solto) ou a assinatura mudou | Use o `.app` empacotado; `tccutil reset ScreenCapture dev.rustzoom.RustZoom` |
| Atalho não responde | Conflito com atalho do sistema ou outro app | Mude em `settings.toml` e Recarregar preferências |
| "Iniciar no login" recusado | App fora de /Applications ou rodando como binário solto | Instale o `.app` em /Applications |
| "App danificado / desenvolvedor não identificado" | Assinatura ad hoc em outro Mac | Clique direito › Abrir, ou assine com Developer ID e notarize |

## Log

- Windows: `%APPDATA%\RustZoom\rustzoom.log`
- macOS: `~/Library/Application Support/RustZoom/rustzoom.log`

O log é local, nunca enviado, e truncado acima de 1 MiB.
