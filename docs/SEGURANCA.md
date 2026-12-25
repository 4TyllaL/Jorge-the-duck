# Segurança e privacidade

## O que o Jorge grava
| Onde | O quê |
|---|---|
| `%APPDATA%\JorgeTheDuck\config.cfg` | posição e preferências, incluindo o nome GDI opcional do monitor de residência, em `chave=valor` |
| `config.cfg.invalido`, `.invalido.1` … `.9` | cópia de um arquivo que ele recusou |
| `config.tmp-<pid>-<n>` | temporário da gravação; sobras com mais de um dia são apagadas ao abrir |
| `diagnostics-<pid>.log` | somente com `JORGE_DIAGNOSTICS=1`; eventos do próprio app e tempos de desenho, até 256 KiB por execução; cheio, descarta os mais antigos |
| `HKCU\…\CurrentVersion\Run`, valor `JorgeTheDuck` | só com **Iniciar com o Windows** ligado |

Da versão antiga (`DuckDebugging`) ele só lê a configuração. A entrada de inicialização antiga é trocada pela nova.

Ele não usa a rede, não lê a área de transferência, não captura teclado e não abre arquivos seus. As anotações do Modo Debug vêm de um campo de texto comum, ficam só na memória (até 2.000 caracteres por pergunta) e são apagadas ao encerrar. **Copiar como Markdown** escreve na área de transferência; a partir daí valem as regras do Windows, inclusive o histórico e a sincronização, se você os usa. Consulta a posição do mouse, a janela em primeiro plano (para devolver o foco) e se há algo em tela cheia.

## Regras
- A gravação de preferências tem um único worker e uma fila limitada. A interface recebe o resultado antes de aplicar a preferência; uma falha mantém o arquivo e a configuração confirmada anteriores.
- A configuração vale inteira ou não vale: chave desconhecida ou repetida, valor inválido ou posição fora de -32768..32767 recusam o arquivo. O original é copiado antes de qualquer gravação. Sem conseguir copiar, ou acima de 64 KiB, nada é gravado.
- Temporários e cópias são criados com `create_new`: nunca abrem um arquivo existente.
- `WM_COMMAND` só aceita os identificadores do menu, sem bits extras.
- A entrada de inicialização só conta como ligada se a linha abre um arquivo. A leitura segue o `CreateProcess`: entre aspas, o nome vai até a próxima aspa; sem aspas, cada trecho antes de um espaço é tentado, com e sem `.exe`; só o nome é procurado nas pastas do sistema e no `PATH`. `REG_SZ` e `REG_EXPAND_SZ` valem; outros tipos, não.
- Ao abrir, `JorgeTheDuck` é regravada se for um texto que não abre nada (vazio, quebrado ou apontando para um arquivo que sumiu). Se não der para saber (rede fora, acesso negado) ou se o valor for de outro tipo, fica como está. Entradas de outros programas nunca são escritas.
- `JORGE_TEST_RUN_KEY` existe para os testes: troca a chave `Run` por uma `HKCU\Software\JorgeTheDuckTeste-…`. Qualquer outro valor é recusado, com aviso, e o Registro não é lido nem escrito.

## Riscos residuais
- Fechar normalmente aguarda as gravações pendentes. Após dois segundos de espera, o app avisa e continua aberto; encerrar à força ou perder energia pode descartar alterações ainda não confirmadas.
- O diagnóstico é de melhor esforço: pode descartar eventos se sua fila de 256 itens encher ou ao encerrar o processo. Os arquivos ficam locais até remoção manual; não há envio de dados nem retenção automática entre execuções.
- Desativar o Jorge em **Aplicativos de inicialização** do Gerenciador de Tarefas não muda o valor em `Run`: o painel continua mostrando ligado.
- O Windows documenta um limite de 260 caracteres para comandos em `Run`; um caminho maior seria gravado e talvez não executado.
- A leitura da linha de comando é uma aproximação: um arquivo que existe mas não é um programa conta como válido, e uma linha sem aspas pode abrir um programa de um trecho anterior do caminho, como o Windows faria.
- Um programa rodando como o mesmo usuário ainda pode mandar comandos válidos, inclusive sair ou ligar a inicialização. Não há fronteira de privilégio aí: ele também poderia editar o registro ou encerrar o Jorge.
- Outro programa pode criar o mutex `Local\DuckDebuggingSingleInstance` e impedir o Jorge de abrir. O nome antigo foi mantido para as duas versões não rodarem juntas.
- A troca do arquivo usa `rename` no mesmo volume, com o conteúdo sincronizado antes. Não é garantia contra queda de energia.
- Se `%APPDATA%` for um link ou junção, o Jorge o segue (redirecionamento legítimo).
- Uma versão antiga que leia um arquivo com chaves de uma futura vai recusá-lo (e guardar a cópia).
- O executável não é assinado.

O atalho opcional `Ctrl`+`Alt`+`J` é registrado no Windows (`RegisterHotKey`), que avisa o Jorge só dessa combinação. Desligado, nada é registrado.

## Como verificar
- `tools\runtime-check.ps1 -CheckNotes`: anotações, confirmação ao descartar e ausência delas em disco. Não aciona a cópia. Abre o painel por um instante.
- `cargo test isolated_clipboard -- --ignored`: a cópia, numa área de transferência separada da sua.
- `tools\runtime-check.ps1 -CheckPersistence`: 50 ciclos de Debug, arquivo bloqueado, alterações rápidas e saída com fila pendente, com APPDATA e Registro isolados e sem usar teclado ou mouse. `-Diagnostics` também verifica os timers quando oculto e resume tempos de desenho. Veja [o procedimento](PERFORMANCE.md).
- `cargo test`: parser, preservação, colisão de temporários, mutex, identificadores e liberação de GDI.
- `tools\security-check.ps1` (Jorge fechado): segunda instância e comandos inválidos no app de verdade, sem teclado nem mouse.
- `cargo audit`: dependências. A única direta é `windows-sys`.
- Inicialização: `cargo test registry` usa o Registro de verdade, sempre numa chave `HKCU\Software\JorgeTheDuckTeste-…` apagada ao final.
- `security-check.ps1` e `smoke.ps1` apontam o app para uma chave isolada, recusam um executável sem esse suporte e reprovam se a sua entrada `JorgeTheDuck` ou `DuckDebugging` mudar. O `security-check.ps1` também testa migração, reparo e o comando de ligar e desligar.
- Em 22/12/2026, no Registro real: `security-check.ps1` passou e a chave `Run` (12 valores) ficou idêntica. O `smoke.ps1` com isolamento também passou, rodado do PowerShell do usuário (gestos pulados, sem `-Gestures`), sem acusar mudança na entrada de inicialização.

## Diagnóstico opcional

O diagnóstico vem desligado. Para uma execução investigativa, defina `JORGE_DIAGNOSTICS=1` no ambiente do processo antes de abri-lo e remova a variável ao terminar. Os arquivos ficam em `%APPDATA%\JorgeTheDuck\diagnostics-<pid>.log` e podem ser apagados com o Jorge fechado.

Cada linha contém tempo relativo em microssegundos, tipo de evento e dois números: identificador de comando, etapa do Debug, visibilidade, estado de notificação do Windows, quantidade de controles ou duração de desenho, conforme o evento. Não inclui texto das perguntas, respostas, teclas, posição do mouse nem conteúdo de outros aplicativos. `tools\runtime-check.ps1 -Diagnostics` ativa isso somente para o processo de teste e copia o relatório para `target` antes de limpar a configuração temporária.

## Teste de login (manual)
Em 22/12/2026, no Windows 11: com a opção ligada, o Jorge abriu sozinho no login seguinte, com uma única instância; desligada, a entrada saiu do Registro e ele não abriu no login posterior.

Abra o Jorge pelo Explorador de Arquivos. Um processo iniciado de dentro de um app empacotado pode gravar o Registro numa cópia privada, que o Windows não lê no login.

1. Feche o Jorge, abra o executável de onde ele vai ficar e ligue **Iniciar com o Windows**.
2. No `regedit`, em `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, confira `JorgeTheDuck` com o caminho entre aspas.
3. Saia da sessão e entre de novo. Deve haver um único `jorge-the-duck.exe` no Gerenciador de Tarefas.
4. Feche e abra o Jorge: a chave continua marcada no painel.
5. Desligue a opção e confira que só o valor `JorgeTheDuck` saiu.
