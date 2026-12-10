# Permissões do macOS (TCC)

O macOS protege recursos sensíveis pelo **TCC** (Transparency, Consent and Control). O app pede, o usuário concede em Ajustes do Sistema › Privacidade e Segurança, e o sistema registra a decisão. O RustZoom **não** modifica o banco do TCC, não desativa o SIP nem tenta contornar o mecanismo.

O menu da barra **Permissões…** mostra o estado atual e abre o painel correto. Esse menu existe no código; ainda não foi testado em um Mac.

| Permissão | Necessária? | Para quê | Quando é pedida | Como conceder | Como testar |
|---|---|---|---|---|---|
| **Gravação de Tela e Áudio do Sistema** | Sim | Zoom, desenho (fundo), recorte, fundo do temporizador | No primeiro uso de uma função de captura (`CGRequestScreenCaptureAccess`), **nunca na inicialização** | Ajustes › Privacidade e Segurança › Gravação de Tela e Áudio do Sistema › ativar RustZoom. Pode exigir reabrir o app | Ctrl+1 deve mostrar a tela ampliada. Sem permissão, aparece o alerta "Captura indisponível" ou a imagem só com o papel de parede |
| Acessibilidade | Não | — | Nunca | — | Os atalhos usam Carbon `RegisterEventHotKey`, que não exige permissão |
| Monitoramento de Entrada | Não | — | Nunca | — | Nenhum hook de teclado é instalado |
| Microfone | Não (0.1.0) | Futuro: áudio na gravação | — | — | — |
| Câmera | Não | Futuro: webcam | — | — | — |

## Observações

- A permissão é associada à **identidade de assinatura** do app. Um app assinado *ad hoc* (`codesign --sign -`), recompilado com outra assinatura, pode precisar de nova concessão. Em desenvolvimento, quando o binário é rodado direto pelo Terminal (`cargo run`), quem recebe a permissão é o **Terminal**.
- Em macOS 15+, o sistema pode voltar a pedir a confirmação de Gravação de Tela periodicamente. Isso é comportamento do SO.
- `Iniciar no login` usa `SMAppService.mainApp` e só funciona com o `RustZoom.app` instalado (ex.: em `/Applications`).

## Diagnóstico

```sh
# Estado do app (requer o bundle):
codesign -dv --verbose=2 /Applications/RustZoom.app
# Logs do TCC para o app (não altera nada):
log show --last 5m --predicate 'subsystem == "com.apple.TCC"' | grep -i rustzoom
# Limpar SÓ a decisão do RustZoom, para testar o pedido de novo (ferramenta oficial):
tccutil reset ScreenCapture dev.rustzoom.RustZoom
```
