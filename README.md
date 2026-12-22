# 🦆 Jorge the Duck

> **"Bro, it's just a duck."**

*A câmera treme. Zoom no canto da sua barra de tarefas. Tem um pato ali. Ele olha direto para a lente.*

**Jorge the Duck** é um pato de borracha que mora no seu Windows e ouve você explicar o bug até você mesmo descobrir a resposta. *A rubber duck debugging companion*, por **NT Studio**.

<p align="center">
  <img src="docs/superpowers/specs/poses.png" alt="Jorge em várias poses: parado, amassado, pendurado, andando e dormindo" width="720">
  <br><em>Fotos do crachá. O RH pediu uma. Ele mandou quinze.</em>
</p>

---

## 🎬 Episódio piloto: "O Bug"

> **JORGE** *(no confessionário)*
> "Ele disse que ia levar cinco minutos. Isso foi terça."

> **JORGE**
> "Meu trabalho é ficar parado ouvindo. Sou o funcionário mais produtivo deste escritório e o único que não marcou reunião sobre isso."

> **JORGE** *(olha para a câmera)*
> "Ele fez `console.log('aqui')`. Depois `console.log('aqui 2')`. Eu só queria que você visse."

---

## 📋 Descrição do cargo

| Tarefa | Como Jorge executa |
|---|---|
| Ouvir o bug | Clique nele. Ele fala. Nem sempre o que você quer ouvir. |
| Reunião de alinhamento | **Modo Debug:** cinco perguntas. Nenhuma resposta é gravada. |
| Aguentar pressão | Segure o clique. Ele vai amassando e, quando você solta, estica e balança até voltar. |
| Home office forçado | Arraste, arremesse. Ele voa, quica nas bordas, escorrega e para na barra de tarefas. |
| Sumir na apresentação | Algo em tela cheia? Ele desaparece. Profissionalismo. |
| Trabalhar pouco | Você escolhe o quanto ele se mexe. |

### Planos de carreira

- **Estátua:** não sai do lugar. Faz o mínimo, muito bem feito.
- **Passeador:** dá uma volta, olha em volta, volta para a mesa.
- **Explorador:** está em todo lugar, ninguém pediu.

---

## 🔥 Modo Trash (não aprovado pelo RH)

Ligue no painel e Jorge perde o filtro, piorando conforme você o irrita.

Ligue **Palavrões** e ele perde o emprego. Vem desligado, porque o RH insistiu. O modo normal continua limpo e não há ofensa a grupo nenhum, só raiva sincera contra o seu código.

> **JORGE** *(depois do quinto aperto)*
> "EU VOU PEDIR DEMISSÃO."
> *(não pediu)*

---

## 🏢 Como contratar

Precisa de Windows 64 bits e [Rust](https://rustup.rs). Testado no Windows 11 com o toolchain `x86_64-pc-windows-gnu`. Ainda não há instalador nem executável pronto para baixar.

```powershell
cargo build --release
```

O executável sai em `target\release\jorge-the-duck.exe`. Abra e ele já está trabalhando, o que é mais do que dá para dizer de muita gente na segunda-feira.

**Botão direito** no pato ou no ícone da bandeja abre o painel: tamanho (Pequeno, Médio, Grande), comportamento, Modo Trash, Palavrões, som (desligado por padrão), sempre no topo, mostrar e iniciar com o Windows.

**Sem mouse:** selecione o ícone na bandeja (`Win`+`B`, setas) e aperte `Enter` ou a tecla de menu. Abre o menu do Windows com as mesmas opções, letras de atalho e os passos do Modo Debug. Com um leitor de tela ligado, o botão direito também abre esse menu.

**Para remover:** desligue **Iniciar com o Windows**, clique em **Sair** e apague o executável e a pasta `%APPDATA%\JorgeTheDuck`.

---

## 🕵️ Relatório de segurança (conduzido pelo estagiário)

- Não usa a rede e não envia nada.
- Não lê o que você digita. Nem sabe se você está digitando.
- Olha a posição do mouse e se há um programa em tela cheia, para saber onde e quando aparecer.
- O Modo Debug não tem campo de resposta: não há o que gravar.
- Grava a configuração em `%APPDATA%\JorgeTheDuck\config.cfg`. Se ela tiver algo inválido, guarda uma cópia `config.cfg.invalido` e avisa. Detalhes em [docs/SEGURANCA.md](docs/SEGURANCA.md).
- Só mexe no registro se você ligar **Iniciar com o Windows** (chave `Run` do seu usuário).

> **JORGE**
> "Patos não precisam de auditoria. Passei mesmo assim."

Quem vem da versão antiga (`DuckDebugging`) mantém posição e preferências.

---

## 🛠️ Para o pessoal de TI

Rust puro com `windows-sys`, sem Electron e sem motor de jogo. O desenho é pixel art escrita à mão no próprio código, e o "quack" é sintetizado na hora.

```powershell
cargo test
```

```
src/
  window.rs     a sala de reunião (tudo passa por aqui)
  duck.rs       humor e poses
  physics.rs    gravidade, quique, arremesso
  roam.rs       passeios e cochilos
  dialogue.rs   o que ele fala (leia por sua conta)
  debug_mode.rs as cinco perguntas
  sprite.rs     o rosto da empresa
  flyout.rs     o painel
  menu.rs       o menu para teclado e leitor de tela
```

Teste de fumaça no app de verdade (depois do `cargo build --release`, com o Jorge fechado): `tools\smoke.ps1`. Ele usa o seu teclado e puxa o foco, então rode com o PC livre; com `-Gestures` usa também o mouse. O que falta testar está no [backlog](docs/BACKLOG.md). Gravações curtas do app estão em [docs/demo](docs/demo).

---

## 📎 Limitações conhecidas

- Arremessado, ele não passa para outro monitor. Arrastado, passa.
- O painel aceita teclado depois de aberto, mas pelo teclado a bandeja abre o menu. Os botões do balão não recebem foco: use o menu.
- Ainda não foi testado com o Narrator.
- O executável não é assinado, então o Windows pode avisar antes de abrir.
- Ele some quando há tela cheia em **qualquer** monitor.

---

## ⚖️ Licença

[MIT](LICENSE): pode usar, modificar e redistribuir, mantendo o aviso de copyright da NT Studio.

---

## 🏆 Premiação de fim de ano

- **Melhor ouvinte:** Jorge.
- **Funcionário que mais caiu da mesa:** Jorge.
- **Menos útil que pareceu:** ninguém. Era você que sabia a resposta o tempo todo.


Mudanças por versão em [CHANGELOG.md](CHANGELOG.md).
