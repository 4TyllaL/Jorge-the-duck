# Backlog

Situação em 22/12/2026. Nenhum P0 conhecido.

## Atualização de 23/12/2026 — primeiro lote do roadmap

- CI configurada em `.github/workflows/windows.yml` para GNU e MSVC. O workflow ainda precisa executar no GitHub; a validação local foi em GNU.
- Suíte local com 111 testes passando, incluindo os 14 testes do módulo de Registro em chaves isoladas. Formatação, Clippy e build release passaram.
- `tools/runtime-check.ps1` permite repetir 50 ciclos de Debug, incluindo avanço, retorno, cancelamento e conclusão, sem teclado ou mouse. A sonda também cobre fala/pulinho antes do Debug, arquivo bloqueado e saída com alterações pendentes.
- Gravação movida para um worker único, com confirmação antes de aplicar as preferências, fila limitada e agrupamento de posições pendentes. Timers de animação e passeio são suspensos quando oculto.
- Controles acessíveis do balão agora são preservados por ação ao mudar nomes e acrescentar Voltar. Há um teste de regressão dessa preservação.
- A falha intermitente abaixo **permanece aberta**: 50 ciclos consecutivos passaram também antes da alteração, portanto as repetições bem-sucedidas não identificam sua causa. O diagnóstico opcional registra a etapa, a visibilidade e a quantidade de controles para a próxima ocorrência.
- Smoke com teclado/mouse e reinício real do Explorer não foram repetidos neste lote. [Procedimento e medições](PERFORMANCE.md).

## P1

Atualização de monitores em 23/12: 115 testes passando e seletor validado nas duas telas reais a 96 DPI. Testes físicos de DPI misto e reconexão continuam pendentes. O diagnóstico reproduziu ausência de controles quando o Windows sinalizou estado ocupado e o Jorge se ocultou; ainda não há evidência de que esse foi o motivo das falhas históricas abaixo. [Detalhes e matriz](MONITORES.md).
- **Falha intermitente sem causa conhecida:** no smoke test, o botão "Fechar Modo Debug" às vezes não aparece (5 de 20 rodadas antes; em 22/12, 1 de 2 rodadas completas). Uma sonda com 12 voltas do Modo Debug não reproduziu. A mensagem de falha agora diz se o balão e o pato estavam visíveis.

## P2
- Escalas 125%, 150% e 200% do painel e do balão são conferidas por teste de desenho, não por inspeção visual em uma sessão com essas escalas.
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
**Explorer reiniciado:** reinicie o "Windows Explorer" pelo Gerenciador de Tarefas; o ícone deve voltar à bandeja.

**DPI e monitores:** mude a escala (100% a 200%) e desconecte um monitor com o Jorge aberto; ele deve continuar visível e o painel e o balão legíveis.
