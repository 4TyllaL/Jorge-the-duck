# Notas de versão

## 1.0.0 (não publicada)

### Modo Debug
- Cada pergunta tem um campo opcional para a resposta, só em memória. No fim, **Copiar como Markdown** monta um texto pronto para uma issue.
- O campo só recebe o teclado quando você clica nele ou escolhe **Incluir resposta** no menu. `Ctrl`+`Enter` avança, `Esc` devolve o foco.
- Encerrar ou sair com respostas não copiadas pede confirmação.
- Esconder o Jorge não cancela mais o Modo Debug: ele volta na mesma pergunta.

### Roteiros
- O Modo Debug começa perguntando do que se trata: **Bug**, **Revisão** de código ou **Decisão** técnica, cada um com cinco perguntas.
- Trocar de roteiro não apaga respostas: o Markdown sai com uma seção para cada roteiro respondido.

### Modo Padrinho
- Terno, chapéu, charuto e falas próprias, em todas as poses. Vem desligado e fica no painel e no menu da bandeja.
- Ligar o Modo Padrinho desliga o Modo Trash, e vice-versa.

### Atalho global
- `Ctrl`+`Alt`+`J` abre o Modo Debug de qualquer programa. Vem desligado; ligue no painel ou no menu da bandeja.
- Se outro programa já usa a combinação, o Jorge avisa e a opção continua desligada.

### Pausa e movimento reduzido
- **Pausar** no painel ou na bandeja: por 30 minutos, 1 hora ou até você encerrar. Ele cochila parado, sem passeio nem sons, e responde se você chamar. O painel e a dica do ícone mostram até quando.
- A pausa não é gravada: sair do Jorge a encerra.
- Com os efeitos de animação do Windows desligados, ele não passeia, não respira e não dá pulinhos. Arrastar e cair continuam.

### Painel
- Mudar um ajuste não fecha o painel.
- **Modo Debug** tem o mesmo destaque de **Falar comigo**; **Monitor** foi para o rodapé.

### Monitores e escala
- Escolha do monitor de residência pelo painel ou menu da bandeja, com preferência persistida antes de mover o pato.
- Recuperação pelas áreas reais dos monitores, cobrindo coordenadas negativas e espaços vazios de arranjos em L.
- Desconectar a residência não apaga a preferência nem a posição salvas; o retorno tenta recuperá-las.
- Painel consulta seu próprio DPI no monitor de abertura; painel e balão refazem o layout quando a escala muda.
- Reflow de DPI mantém a continuidade do arrasto e preserva os controles acessíveis do balão.
- Sonda pode verificar geometria e o seletor nativo nas telas reais; cenários visuais informam quando o Windows está impedindo o Jorge de aparecer.

### Infraestrutura e desempenho
- CI Windows configurada para GNU e MSVC, com formatação, Clippy, testes comuns, testes de Registro isolados e build release.
- Preferências gravadas por um worker com fila ordenada; mudanças são aplicadas após a confirmação do disco. Posições pendentes consecutivas podem ser agrupadas.
- Saída aguarda as gravações pendentes sem bloquear a interface; se a espera exceder dois segundos, avisa e mantém o app aberto.
- Pato oculto suspende animação e passeio; Estátua dispensa o timer de passeio.
- Sonda de runtime com 50 ciclos de UI Automation, medições de processo e teste de arquivo bloqueado, sem teclado nem mouse.
- Diagnóstico local opcional, limitado aos 256 KiB mais recentes de cada execução e sem conteúdo de falas ou teclas.
- Controles do balão preservam sua identidade por ação ao acrescentar Voltar ou mudar o nome de Próxima; a falha intermitente histórica ainda está em investigação.
- Falhas relevantes na criação da janela, na bandeja e na apresentação gráfica passam a ser verificadas.
- Se a bandeja não estiver pronta (no login, por exemplo), o Jorge abre assim mesmo e tenta pôr o ícone a cada segundo.
- Sem a opção Palavrões, as falas do Modo Trash não têm mais palavrão. Desligar o Modo Trash também desliga Palavrões.

### Interação
- Ícone próprio no executável e na bandeja.
- Andando, ele aparece de perfil, virado para o lado em que vai.
- Aperto contínuo: o corpo vai achatando enquanto você segura e volta com um balanço elástico, sempre em linhas inteiras de pixel.
- Arremesso rente à barra escorrega e desacelera, em vez de parar na hora.
- Ele encosta de verdade nas bordas da tela e se deforma na batida.
- O pulinho acompanha o tamanho escolhido.
- Balões com frases longas ficam mais tempo.

### Correções
- O passeio não congela mais enquanto você digita ou clica; ele só espera se o ponteiro estiver em cima dele.
- Uma falha ao salvar não apaga mais a configuração anterior.
- Configuração ilegível ou corrompida é avisada e preservada, em vez de virar o padrão em silêncio.
- Esconder, tela cheia, troca de DPI ou de monitor no meio de um gesto não deixam o pato preso.
- O ícone da bandeja é removido ao sair.
- Salvar não falha mais com "Acesso negado" quando outro programa está lendo a configuração.

### Segurança
- Uma configuração com qualquer valor inválido é recusada inteira e copiada antes, em vez de ser aproveitada pela metade e sobrescrita.
- Cópias de arquivos recusados não se sobrescrevem, e a gravação nunca abre um temporário que já exista.
- Comandos inválidos vindos de outros programas são ignorados (antes, um deles fechava o Jorge).
- A entrada de inicialização é corrigida quando o executável mudou de lugar.
- Ligar **Iniciar com o Windows** funciona mesmo sem a chave `Run`, e a opção só aparece ligada se o Windows puder executar o valor.
- Um comando de inicialização quebrado, vazio ou sem arquivo não conta mais como ligado, e é reparado ao abrir.
- Os scripts de teste não tocam mais na sua inicialização automática.

### Acessibilidade
- O painel expõe cada controle com nome, função e estado, e aceita Tab, Shift+Tab, setas, Espaço, Enter e Esc, com marca de foco visível.
- Os botões do Modo Debug no balão são expostos a leitores de tela.
- Fechar o painel ou o menu devolve o foco ao programa em que você estava.
- Mais contraste nos textos secundários e nas chaves desligadas.
- Menu nativo do Windows, com letras de atalho e os passos do Modo Debug, ao acionar a bandeja pelo teclado ou com leitor de tela ligado.
