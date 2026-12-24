# Monitores e escala

## Escolher onde o Jorge fica

No painel, use **Monitor**, ao lado do Modo Debug. Pelo menu da bandeja, use **Escolher monitor**. O seletor nativo lista as telas conectadas, identifica a principal e marca a preferência salva.

A escolha é gravada antes de mover o pato. **Voltar ao canto** considera o monitor escolhido. Um arrasto concluído em outra tela também salva essa tela como a nova residência; o arremesso continua limitado às bordas do monitor atual.

Se a tela escolhida estiver desconectada, o Jorge se recupera para uma área de trabalho real disponível. Esse reposicionamento automático não substitui a preferência nem a posição salvas; ao receber a mudança de telas com o monitor novamente disponível, tenta recuperá-las. Uma nova escolha ou um arrasto concluído é uma alteração explícita de preferência.

A referência salva é o nome GDI, como `\\.\DISPLAY2`. Ela não identifica fisicamente a tela por número de série: se o Windows renumerar os dispositivos ou mudar a disposição, pode ser necessário escolher a tela novamente.

## Como a recuperação funciona

O app enumera os monitores e suas áreas de trabalho com `EnumDisplayMonitors` e `GetMonitorInfoW`. A recuperação considera o corpo visível do sprite, sem exigir que toda a margem transparente caiba na tela. Assim ele pode encostar nas bordas sem ficar perdido nos espaços vazios de uma disposição em L.

O painel é criado inicialmente no ponto de abertura e consulta o próprio `GetDpiForWindow`, em vez de usar o DPI do pato em outra tela. Mudanças de DPI disparam um novo layout, incluindo os controles nativos acessíveis. O balão guarda somente seu conteúdo atual na memória e o redesenha com a nova escala, preservando as ações dos controles.

O tratamento de DPI do pato consulta a janela em uma mensagem posterior, sem guardar nem dereferenciar o ponteiro temporário de `WM_DPICHANGED`. O redimensionamento preserva o centro para reduzir oscilações na fronteira entre escalas; durante um arrasto, ajusta a origem do gesto sem criar velocidade artificial. Um gesto é cancelado quando a topologia das telas muda.

Referências das APIs: [enumeração de monitores](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-enumdisplaymonitors), [informações do monitor](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getmonitorinfow), [DPI da janela](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getdpiforwindow) e [mensagem de mudança de DPI](https://learn.microsoft.com/en-us/windows/win32/hidpi/wm-dpichanged).

## Configuração e compatibilidade

A configuração existente continua válida. A chave opcional `monitor` é escrita ao escolher a tela ou salvar uma posição de residência. Nomes malformados ou repetidos são recusados pelo parser, assim como as demais preferências.

Uma versão antiga que não conhece `monitor` recusará o arquivo e guardará a cópia de segurança conforme sua regra de chaves desconhecidas. Ao voltar para um executável antigo, preserve a configuração antes de abri-lo. Os limites de coordenadas existentes permanecem em -32768 a 32767.

## Validação de 23/12/2026

- **115 testes Rust passaram**, incluindo Registro isolado, configuração, geometria em L, retorno da residência, balão em 96/120/144/192 DPI e continuidade do arrasto durante reflow.
- Formatação, Clippy e build release passaram. `tools/security-check.ps1` passou e confirmou que a entrada real de inicialização não mudou.
- A sonda de runtime validou duas telas reais a 96 DPI, incluindo uma com coordenadas negativas, a recuperação de uma janela em `(30000,30000)` e a preservação de uma preferência de monitor ausente.
- O seletor foi acionado por UI Automation e escolheu uma tela diferente da atual; a janela se moveu e a preferência foi persistida.
- Arquivo temporariamente bloqueado: resposta máxima observada de 0,107 ms. Onze alterações rápidas foram confirmadas antes da saída. Esses números são uma verificação pontual, não uma medição estatística de latência.

Com o Jorge fechado, na raiz do projeto:

```powershell
cargo test --locked
cargo build --locked --release
powershell -NoProfile -ExecutionPolicy Bypass -File tools/runtime-check.ps1 -CheckMonitors -GeometryOnly -CheckMonitorPicker -CheckPersistence -Diagnostics -OutputPath target/runtime-monitors.json
```

`-GeometryOnly` não executa nem considera aprovados os ciclos visuais de Debug e os cenários de consumo. `-CheckMonitorPicker` abre brevemente o menu do processo de teste, escolhe um item por UI Automation e restaura o foco; não usa teclado nem mouse. A configuração e a chave de Registro são temporárias.

Nesta sessão, o Windows retornou estado de notificação 2 e o Jorge se ocultou, impedindo os ciclos visuais completos. O diagnóstico registrou `fullscreen_hidden=1` antes do pedido de Debug. A sonda agora informa a indisponibilidade da sessão, em vez de relatar apenas controles ausentes, e preserva o log mesmo em falha. Isso reproduz uma condição que explica controles ausentes, mas não prova que ela causou as falhas históricas do smoke test. Referência: [estado de notificações do Windows](https://learn.microsoft.com/pt-br/windows/win32/api/shellapi/ne-shellapi-query_user_notification_state).

## Conferências manuais pendentes

| Cenário | Situação |
|---|---|
| Duas telas a 100%, com coordenadas negativas | Geometria e escolha de monitor verificadas no app real |
| Espaços vazios em L | Geometria coberta por teste; disposição física ainda pendente |
| Desconectar e reconectar fisicamente a residência | Transição coberta por teste de geometria; cabo real ainda pendente |
| Escalas 125%, 150% e 200% | Desenho do painel e do balão coberto; inspeção visual ainda pendente |
| Arrastar entre telas com DPI diferentes | Continuidade do gesto coberta por teste; sessão física ainda pendente |

Os passos físicos acima não são substituídos pela postagem de mensagens de mudança de tela usada na sonda.
