# Guia do usuário — RustZoom 0.1.0

O RustZoom é uma ferramenta para apresentações e demonstrações. Com ele você pode:
- ampliar a tela;
- desenhar e escrever sobre ela;
- capturar imagens;
- gravar vídeo;
- mostrar um temporizador de intervalo.

Ele fica em segundo plano e responde a atalhos de teclado.

> Projeto pessoal e independente, inspirado no Sysinternals ZoomIt. Não é um produto Microsoft. Não envia nada para a internet e não tem telemetria.

**Disponibilidade por plataforma.** No **Windows**, todas as funções deste guia foram testadas. No **macOS**, a versão 0.1.0 inclui zoom, desenho, recorte e temporizador, mas ainda **não foi testada em um Mac**. Live Zoom e gravação estão planejados no macOS.

---

## 1. Iniciar

### Windows
- **Portátil:** execute `rustzoom.exe`.
- **Instalado:** Menu Iniciar › RustZoom. Para instalar, veja [Instalação](../development/Installation.md).

Nenhuma janela abre. Um ícone (lupa sobre um quadrado azul-petróleo) aparece na **área de notificação**. Ele pode estar escondido no menu **^**; arraste-o para a barra para mantê-lo visível.

Se você abrir o RustZoom de novo, um aviso informa que ele já está em execução.

### macOS
Abra `RustZoom.app`. O ícone de lupa aparece na **barra de menus**, e não há ícone no Dock. Na primeira vez que usar zoom, desenho ou recorte, o macOS pede a permissão **Gravação de Tela**. Veja [Permissões](../macos/Permissions.md).

## 2. Menu da bandeja / barra de menus

Clique no ícone para abrir o menu. Ele lista:
- todas as funções, com os atalhos ao lado;
- itens "(planejado)" em cinza, que ainda não existem;
- os itens Mostrar temporizador, Abrir pasta de capturas/gravações, Configurações (Preferências no macOS), Iniciar com o sistema, Sobre e Sair.

No Windows, um **duplo clique** no ícone abre as Configurações.

## 3. Ampliar a tela (Ctrl+1)

1. Pressione **Ctrl+1**. A tela congela e é ampliada 2× ao redor do cursor.
2. **Mova o mouse** para percorrer a imagem.
3. Use a **roda do mouse** ou **↑/↓** para aproximar ou afastar (de 1× a 32×).
4. **Clique** para começar a desenhar sobre a imagem ampliada (seção 5).
5. **Esc** ou **clique direito** fecha o zoom.

Para conteúdo em movimento, como vídeos ou digitação, use o **Live Zoom**.

## 4. Live Zoom (Ctrl+4) — Windows

A tela é ampliada **sem congelar**, e você continua usando os programas normalmente.
- **Ctrl+↑ / Ctrl+↓** muda o nível.
- **Ctrl+2** congela a imagem atual para desenhar sobre ela.
- **Esc** ou **Ctrl+4** sai.

Enquanto o Live Zoom está ativo, a tecla Esc é usada pelo RustZoom.

## 5. Desenhar (Ctrl+2, ou clique durante o zoom)

Arraste com o botão esquerdo para desenhar à mão livre.

| Para desenhar… | Segure | e arraste |
|---|---|---|
| Linha reta | Shift | ✓ |
| Retângulo | Ctrl | ✓ |
| Elipse | Tab | ✓ |
| Seta | Ctrl+Shift | ✓ |

- **Cores:** R vermelho, G verde, B azul, Y amarelo, O laranja, P rosa, ou os números 1–8 (7 = branco, 8 = preto).
- **Marca-texto:** Shift + tecla de cor, depois desenhe.
- **Espessura:** roda do mouse ou ↑/↓.
- **Texto:** T, digite, depois Esc para confirmar (Enter quebra a linha). Ajuste o tamanho com ↑/↓.
- **Borracha:** D liga/desliga; clique sobre o desenho a apagar.
- **Desfazer:** Ctrl+Z.
- **Limpar tudo:** E.
- **Quadro branco / quadro negro:** W / K (pressione de novo para voltar).
- **Copiar / salvar:** Ctrl+C / Ctrl+S.
- **Sair:** Esc ou clique direito. Se o desenho foi aberto pelo zoom, você volta ao zoom e os desenhos são descartados.

## 6. Capturar

| Ação | Como |
|---|---|
| Copiar a tela ampliada ou desenhada | Ctrl+C dentro do zoom/desenho |
| Salvar a tela ampliada ou desenhada | Ctrl+S dentro do zoom/desenho |
| Recortar uma região para a área de transferência | **Ctrl+6**, arraste e solte |
| Recortar uma região e salvar PNG | **Ctrl+Shift+6**, arraste e solte |

Os arquivos vão para **Imagens\RustZoom**, com nome do tipo `RustZoom_2026-12-10_14-30-05.png`. Nenhum arquivo é sobrescrito.

## 7. Gravar a tela (Ctrl+5) — Windows

1. **Ctrl+5** começa a gravar o monitor onde está o mouse. **Ctrl+Shift+5** permite escolher uma região antes.
2. O aviso **● REC** aparece no topo (ele não sai no vídeo) e o ícone da bandeja ganha um ponto vermelho.
3. Você pode usar zoom, Live Zoom e desenho durante a gravação.
4. **Ctrl+5** de novo, ou **Parar gravação** no menu, encerra.
5. O vídeo MP4 é salvo em **Vídeos\RustZoom**.

A gravação não tem áudio nesta versão.

## 8. Temporizador (Ctrl+3)

Mostra uma contagem regressiva em tela cheia (padrão: 10 minutos).

| Tecla | Efeito |
|---|---|
| Espaço | Pausar/continuar |
| ↑ ↓ | ±1 minuto |
| → ← | ±10 segundos |
| R | Reiniciar |
| H | Esconder (continua contando) |
| Ctrl+3 | Mostrar de novo |
| Esc | Cancelar |

Ao terminar, toca um som e aparece um aviso.

## 9. Configurar

- **Windows:** bandeja › **Configurações…**. Ali você ajusta:
  - atalhos (clique no campo e pressione a nova combinação);
  - zoom, cor, espessura, fonte, temporizador e pastas;
  - gravação e início com o Windows.
  
  Clique **OK** para salvar e aplicar.
- **macOS:** menu › **Preferências…** abre o arquivo `settings.toml` no TextEdit. Salve-o e use **Recarregar preferências**.

Todas as opções estão em [Preferências](../features/Preferences.md).

### Alterar atalhos

Cada atalho precisa de pelo menos um modificador (Ctrl, Shift, Alt/Option, Win/Command). Se o atalho já estiver em uso por outro programa, o RustZoom avisa e aquela função fica sem atalho até você escolher outro. Ela continua disponível pelo menu.

### Iniciar com o sistema

Menu › **Iniciar com o Windows** (ou **Iniciar no login** no macOS).

## 10. Encerrar

Menu › **Sair** (Windows) ou **Encerrar RustZoom** (macOS). Uma gravação em andamento é finalizada e salva antes de sair.

## 11. Problemas?

Veja [Solução de problemas](../troubleshooting/Troubleshooting.md). O log fica em `%APPDATA%\RustZoom\rustzoom.log` (Windows) ou `~/Library/Application Support/RustZoom/rustzoom.log` (macOS).
