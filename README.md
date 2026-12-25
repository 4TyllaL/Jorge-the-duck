<p align="center">
  <img src="docs/banner.svg" alt="Jorge the Duck, um pato de borracha na barra de tarefas, dizendo: Explica essa linha pra mim, devagar." width="100%">
</p>

<p align="center">
  <a href="#instalar">Instalar</a>&nbsp;&nbsp;·&nbsp;&nbsp;<a href="#privacidade">Privacidade</a>&nbsp;&nbsp;·&nbsp;&nbsp;<a href="docs/SEGURANCA.md">Segurança</a>&nbsp;&nbsp;·&nbsp;&nbsp;<a href="CHANGELOG.md">Mudanças</a>
</p>

<img src="docs/interacoes.svg" alt="Feito para ser mexido. Clique: ele responde. Aperte: amassa e volta balançando. Arremesse: voa, quica nas bordas e para na barra de tarefas." width="100%">

<img src="docs/debug.svg" alt="Modo Debug, cinco perguntas sem resposta gravada: o que você esperava; o que aconteceu; consegue reproduzir; o que mudou antes; onde o problema começa." width="100%">

<img src="docs/temperamento.svg" alt="Você decide quanto ele se mexe: Estátua, Passeador ou Explorador. O Modo Trash vem desligado." width="100%">

## Instalar

O projeto é distribuído pelo repositório no GitHub. Para compilar e executar, precisa de Windows 64 bits e [Rust](https://rustup.rs).

```powershell
cargo build --release
```

Depois abra `target\release\jorge-the-duck.exe`. O botão direito no pato mostra todos os ajustes.

**Modo Debug:** cinco perguntas para um bug, uma revisão de código ou uma decisão técnica. Responda se quiser e copie tudo como Markdown.

**Modo Padrinho:** ligue no painel para ele vestir terno, chapéu e charuto, e falar à altura.

**Atalho:** ligue **Atalho Ctrl+Alt+J** no painel para abrir o Modo Debug de qualquer programa. Vem desligado.

**Pausar:** 30 minutos, 1 hora ou até você encerrar, pelo painel ou pela bandeja. Sem passeio e sem sons. Se os efeitos de animação do Windows estiverem desligados, ele também fica parado.

**Mais de uma tela:** use **Monitor** no painel ou **Escolher monitor** no menu da bandeja. [Comportamento e limites](docs/MONITORES.md).

## Privacidade

Jorge não usa a rede e não lê o que você digita em outros programas. As respostas que você anotar no Modo Debug ficam só na memória e somem ao encerrá-lo; copiá-las é escolha sua. Guarda as preferências em `%APPDATA%\JorgeTheDuck`; a opção de iniciar com o Windows usa o Registro. O diagnóstico local é opcional e vem desligado: seus limites e como ativá-lo estão em [Segurança](docs/SEGURANCA.md).

<br>

<details>
<summary>Uso sem mouse, remoção e limitações</summary>

<br>

**Sem mouse:** selecione o ícone na bandeja (`Win`+`B`, setas) e aperte `Enter`. Abre o menu do Windows com todas as opções e os passos do Modo Debug. **Incluir resposta** leva o teclado ao campo de anotação: `Ctrl`+`Enter` avança e `Esc` devolve o foco.

**Remover:** desligue **Iniciar com o Windows**, clique em **Sair** e apague o executável e a pasta `%APPDATA%\JorgeTheDuck`.

**Limitações:** arremessado, ele não troca de monitor. Ele some quando há tela cheia em qualquer monitor. Os botões do balão não recebem foco pelo teclado. Ainda não foi testado com o Narrator. O executável não é assinado, então o Windows pode avisar antes de abrir.

</details>

<details>
<summary>Para quem vai mexer no código</summary>

<br>

Rust com `windows-sys`, sem Electron e sem motor de jogo. O pato é pixel art escrita à mão no código, e o "quack" é sintetizado na hora.

`cargo test --locked` roda os testes, incluindo o Registro em chaves isoladas. `tools\runtime-check.ps1 -CheckPersistence -CheckNotes` exercita 50 ciclos do Modo Debug e a gravação, sem teclado nem mouse; exige o Jorge fechado. `tools\smoke.ps1` testa o app de verdade, mas usa o seu teclado: rode com o PC livre. `python tools\make_readme.py` redesenha as imagens desta página.

[Roadmap](docs/ROADMAP.md) · [Desempenho e validação](docs/PERFORMANCE.md) · [Backlog](docs/BACKLOG.md) · [Gravações](docs/demo)

</details>

<br>

<p align="center"><sub><a href="LICENSE">Licença MIT</a> · NT Studio</sub></p>
