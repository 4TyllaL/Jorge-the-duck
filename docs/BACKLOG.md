# Backlog

Situação em 22/12/2026. Nenhum P0 conhecido.

## P1
- **Falha intermitente sem causa conhecida:** no smoke test, o botão "Fechar Modo Debug" às vezes não aparece (5 de 20 rodadas antes; em 22/12, 1 de 2 rodadas completas). Uma sonda com 12 voltas do Modo Debug não reproduziu. A mensagem de falha agora diz se o balão e o pato estavam visíveis.
- **Narrator não testado.** Roteiro abaixo.

## P2
- A janela do pato expõe só o nome; as ações ficam no menu da bandeja.
- O balão não tem "live region": leitores de tela podem não anunciar falas novas.
- Os botões do balão não recebem foco pelo teclado (o balão não ativa). Use o menu.
- Escalas 125%, 150% e 200% do painel são conferidas por teste de desenho, não na tela. O balão não foi conferido nelas.
- O executável MSVC só passou pelo `security-check.ps1`, não pelo smoke test.
- Não há prova por mutação de que a verificação de foco reprova (por exemplo, tirando `WS_EX_NOACTIVATE`).

## Gestos (22/12/2026, Windows 11, `smoke.ps1 -Gestures`, build release GNU)
Segunda rodada: as 21 verificações passaram.

| Cenário | O que o teste exige | Resultado |
|---|---|---|
| Arrastar e soltar | segue o mouse (±8 px), volta ao chão, salva a posição | passou |
| Arremesso | continua mais de 100 px depois de solto e assenta | passou |
| Borda direita | fica na tela e volta mais de 20 px no quique | passou |
| Apertar e soltar | a cabeça desce 8 px ou mais e volta ao repouso (±5 px) | falhou na 1ª, corrigido, passou |
| Gesto interrompido | esconder no meio do arrasto não prende o pato no ar | passou |
| Clique | não tira o foco do outro aplicativo | passou |

A falha do aperto era do teste: a ponta do balão entra 40 px na margem transparente da janela, com a cor do contorno, e era medida como a cabeça. O pato voltava ao repouso.

Limites: só a borda direita, um monitor e a escala em uso; o arremesso depende de um movimento de 90 ms; mexer no mouse durante o teste o reprova.

## Camadas de teste
| Camada | Comando | Onde roda |
|---|---|---|
| Automático | `cargo test`, `cargo clippy --all-targets -- -D warnings` | Qualquer Windows, inclusive CI |
| App real, sem entrada | `tools\security-check.ps1` | Jorge fechado |
| Sessão interativa | `tools\smoke.ps1` (usa o teclado) e `-Gestures` (usa o mouse) | PC desbloqueado e sem uso |
| Manual | Roteiros abaixo | Pessoa |

## Roteiros manuais
**Narrator** (`Win`+`Ctrl`+`Enter`):
1. `Win`+`B`, setas até o Jorge, `Enter`: o menu abre e cada item é lido com seu estado.
2. Escolha **Modo Debug**: confira se a pergunta é anunciada; avance e volte pelo menu.
3. Com o Narrator desligado, abra o painel com o botão direito, ligue o Narrator e percorra com `Tab`: nome, função e estado de cada controle; `Esc` devolve o foco.

**Explorer reiniciado:** reinicie o "Windows Explorer" pelo Gerenciador de Tarefas; o ícone deve voltar à bandeja.

**DPI e monitores:** mude a escala (100% a 200%) e desconecte um monitor com o Jorge aberto; ele deve continuar visível e o painel e o balão legíveis.
