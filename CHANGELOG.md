# Notas de versão

## 1.0.0 (não publicada)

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
