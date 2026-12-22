# Backlog

Situação em 22/12/2026. Nenhum P0 conhecido.

## P1
- **Falha intermitente sem causa conhecida:** no smoke test, o botão "Fechar Modo Debug" não apareceu em 5 rodadas seguidas de 20; nas 14 seguintes passou. O teste agora lista os controles presentes quando falha, mas essa mensagem ainda não foi vista em execução.
- **Gestos não executados:** `tools\smoke.ps1 -Gestures` (arrastar, arremessar, quique, apertar, gesto interrompido, clique sem roubar foco) nunca rodou.
- **Narrator não testado.** Roteiro abaixo.
- **Smoke test não repetido depois do hardening** (usa o teclado; precisa do PC livre).

## P2
- A janela do pato expõe só o nome; as ações ficam no menu da bandeja.
- O balão não tem "live region": leitores de tela podem não anunciar falas novas.
- Os botões do balão não recebem foco pelo teclado (o balão não ativa). Use o menu.
- Escalas 125%, 150% e 200% do painel são conferidas por teste de desenho, não na tela. O balão não foi conferido nelas.
- O executável MSVC só passou pelo `security-check.ps1`, não pelo smoke test.
- Os scripts de teste não isolam o Registro (ver riscos em [SEGURANCA.md](SEGURANCA.md)).
- Não há prova por mutação de que a verificação de foco reprova (por exemplo, tirando `WS_EX_NOACTIVATE`).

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
