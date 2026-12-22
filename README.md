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
| Aguentar pressão | Segure o clique. Ele amassa em três estágios. |
| Home office forçado | Arraste, arremesse. Ele cai, quica e volta à barra de tarefas. |
| Sumir na apresentação | Algo em tela cheia? Ele desaparece. Profissionalismo. |
| Trabalhar pouco | Você escolhe o quanto ele se mexe. |

### Planos de carreira

- **Estátua** (o Stanley): não sai do lugar. Faz o mínimo, muito bem feito.
- **Passeador** (o Jim): dá uma volta, olha em volta, volta para a mesa.
- **Explorador** (o Michael): está em todo lugar, ninguém pediu.

---

## 🔥 Modo Trash (a festa que a Angela não aprovou)

Ligue no painel e Jorge perde o filtro, piorando conforme você o irrita.

Ligue **Palavrões** e ele perde o emprego. Vem desligado, porque o Toby insistiu. O modo normal continua limpo e não há ofensa a grupo nenhum, só raiva sincera contra o seu código.

> **JORGE** *(depois do quinto aperto)*
> "EU VOU PEDIR DEMISSÃO."
> *(não pediu)*

---

## 🏢 Como contratar

Precisa de Windows 64 bits e [Rust](https://rustup.rs).

```powershell
cargo build --release
```

O executável sai em `target\release\jorge-the-duck.exe`. Abra e ele já está trabalhando, o que é mais do que dá para dizer do Kevin.

**Botão direito** no pato ou no ícone da bandeja abre o painel: tamanho (Pequeno, Médio, Grande), comportamento, Modo Trash, Palavrões, som (desligado por padrão), sempre no topo, mostrar e iniciar com o Windows.

---

## 🕵️ Relatório de segurança (conduzido por um assistente *do* gerente regional)

- Não usa a rede.
- Não lê o que você digita. Só percebe **se** há atividade, para não andar enquanto você escreve.
- Não grava as respostas do Modo Debug.
- A única coisa salva é a configuração, em `%APPDATA%\JorgeTheDuck\config.cfg`.

> **FALSO.** Patos não precisam de auditoria. **FATO:** ele passou mesmo assim.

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
```

---

## 🏆 Dundies

- **Melhor ouvinte:** Jorge.
- **Funcionário que mais caiu da mesa:** Jorge.
- **Menos útil que pareceu:** ninguém. Era você que sabia a resposta o tempo todo.

---

<sub>Paródia feita com carinho por fãs de <em>The Office</em>. Sem vínculo com a série, seus produtores ou a emissora.</sub>
