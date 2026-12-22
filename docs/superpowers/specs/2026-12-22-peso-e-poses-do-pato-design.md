# Jorge the Duck: peso e poses novas

## Por quê
Apertar, arrastar e soltar parecem uma imagem sendo esticada. A intenção é dar ao pato
a sensação de peso do !StayAlone, sem mudar o que ele é: um pato de debug.

## Objetivos
- Poses desenhadas para cada momento da interação.
- Gravidade: solto, ele cai, quica e assenta na barra de tarefas.

## Fora do escopo
- Andar, manias novas, perceber o computador, lembretes.
- Mudar falas, Modo Trash, menu, som.

## Comportamento
| Momento | O que se vê |
|---|---|
| Clicar e soltar rápido | amassadinha curta, volta com um pulinho, fala |
| Segurar apertado | 3 etapas de aperto, cada vez mais achatado; ao soltar, volta passando do ponto |
| Começar a arrastar | susto de ser pego |
| Arrastando | pendurado, pezinhos balançando; inclina para o lado contrário ao movimento |
| Caindo | corpo esticado, pezinhos soltos |
| Bater no chão | achata conforme a força, quica se vier rápido, assenta |

- Ao soltar com velocidade, ele é arremessado em arco e quica nas laterais.
- O chão é a barra de tarefas do monitor onde ele está. A base do pato encosta nela.
- Ao abrir, em "Resetar posição" ou quando a barra muda, ele vai para o chão.
- A posição é salva depois que ele assenta.
- A sombra só aparece com ele no chão.
- Piscar e respirar parado continuam. As caras do Modo Trash valem nas poses novas.

## Caminhos considerados
1. **Ajustar as molas:** barato, continua com cara de imagem esticada.
2. **Só poses novas:** bonito, sem peso.
3. **Poses novas + física de peso (escolhido):** resolve os dois; dá mais trabalho de desenho.

## Como (decisões minhas, podem mudar)
- `sprite.rs`: poses novas em texto, como hoje; pezinhos aparecem só no ar.
- `physics.rs`: gravidade, quique e balanço. Sai a deformação que reamostra pixels;
  o movimento usa só deslocamentos de pixel inteiro.
- `duck.rs`: estados para pego, caindo e pousando, e a sequência do aperto.
- `window.rs`: chão, salvar ao assentar, desenhar a pose sem deformar.
- Testes da física e dos estados escritos antes do código.

## Conferência
- `cargo test` passando.
- Uma folha com todas as poses para você aprovar o desenho antes de ligar no app.
- Teste no app real: apertar, arrastar, arremessar e soltar do alto.
