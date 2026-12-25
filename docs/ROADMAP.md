# Roadmap de implementação — Jorge the Duck

Proposta de evolução a partir da análise de 22/12/2026. As tarefas abaixo registram o planejamento e o que já foi implementado e validado. O [backlog](BACKLOG.md) mantém o histórico das falhas e das validações manuais.

## Progresso em 23/12/2026

Primeiro lote implementado em boa parte, com validação local GNU e sonda do aplicativo real. O workflow Windows está configurado, mas não foi executado no GitHub nesta sessão. A investigação da falha histórica do Modo Debug continua aberta; ela não foi reproduzida em 50 ciclos antes nem nas repetições após as alterações. Smoke com gestos também permanece pendente. Evidências e limites em [Desempenho e validação](PERFORMANCE.md).

## Objetivo e premissas

Evoluir o Jorge como um companheiro desktop leve e confiável, preservando o funcionamento local e a privacidade atual.

- Manter Windows x64 como plataforma inicial e a pixel art sem interpolação.
- Distribuir o projeto pelo repositório no GitHub, com instruções de compilação e execução no README.
- Preservar os gestos, as preferências existentes e a ausência de roubo de foco nas interações comuns.
- Acrescentar funcionalidades opcionais, com preferências explícitas para som e interrupções.
- Medir antes de otimizar; evitar novas dependências sem benefício claro.
- Não introduzir conta, serviço remoto ou coleta de dados como requisito de uso.

As estimativas representam dias úteis de implementação e validação por uma pessoa familiarizada com Rust/Win32. São faixas de planejamento, sem datas prometidas; disponibilidade de máquinas e testes manuais pode ampliar o calendário.

## Sequência de entregas

| Fase | Resultado | Prioridade | Esforço estimado | Dependência |
|---|---|---|---|---|
| 0 | Baseline confiável e verificações automatizadas | P1 | 1–2 dias | Nenhuma |
| 1 | Modo Debug estável e falhas diagnosticáveis | P1 | 2–4 dias | Fase 0 |
| 2 | Interface responsiva e menor trabalho em repouso | P1 | 3–5 dias | Fases 0 e 1 |
| 3 | Monitores e DPI consistentes | P1 | 2–4 dias | Fase 1 |
| 4 | Pausa, modo discreto e movimento reduzido | P2 | 2–3 dias | Fases 2 e 3 |
| 5 | Roteiros locais de debugging personalizáveis | P2 | 3–5 dias | Fases 1 e 4 |
| 6 | Pomodoro e lembretes locais | P2 | 3–5 dias | Fases 2 e 4 |
| 7 | Idiomas, temas e pacotes locais de falas | P3 | A estimar após definição | Fase 5 |

A fase 3 pode avançar antes da conclusão da fase 2, desde que a integração seja validada. As fases 0–3 representam 8–15 dias úteis de esforço sequencial no planejamento original; parte desse trabalho já foi implementada. As próximas funcionalidades seguem a estabilização dessa base.

## Fase 0 — Baseline e automação

Na análise inicial, dos 107 testes, 94 passaram e 13 falharam por acesso negado ao Registro. Em 23/12, a execução com acesso às chaves isoladas passou nos 107 testes; após as alterações, os 111 testes passaram. A CI separa os testes comuns dos 14 testes do módulo de Registro, sem ignorá-los na suíte completa.

- [x] Separar claramente testes comuns e testes que exigem acesso ao Registro, mantendo ambos obrigatórios no ambiente adequado.
- [x] Configurar CI em Windows com formatação, Clippy, testes e build release usando `Cargo.lock`.
- [x] Executar os testes de Registro em chaves isoladas e verificar sua limpeza; nenhuma alteração na chave real de inicialização.
- [x] Registrar toolchain, versão do Windows, arquitetura, escala e hardware de referência.
- [ ] Medir CPU, memória privada, objetos GDI e tempo de quadro em repouso, movimento, balão aberto e aplicativo oculto.
- [x] Definir metas numéricas iniciais e registrar o procedimento para repeti-las; validação prolongada ainda pendente em `PERFORMANCE.md`.

**Conclusão:** verificações automatizadas reproduzíveis, todos os testes passando no ambiente com as permissões necessárias e baseline de desempenho documentado. Testes interativos permanecem numa sessão dedicada.

## Fase 1 — Estabilidade e diagnóstico

Arquivos principais: `window.rs`, `bubble.rs`, `flyout.rs`, `win.rs` e `tools/smoke.ps1`.

- [x] Investigar a ausência intermitente do botão de encerramento do Modo Debug; registrar estado da sessão, visibilidade, controles e eventos relevantes ao reproduzir.
- [ ] Corrigir a causa identificada e acrescentar uma verificação de regressão que exercite o fluxo responsável.
- [ ] Tratar falhas relevantes de criação de janela, canvas, timer e atualização da bandeja, com recuperação ou aviso compreensível.
- [ ] Revisar reentrância nas chamadas Win32 que podem disparar mensagens síncronas; preservar a proteção existente de empréstimo do estado.
- [x] Extrair gradualmente o tratamento dos comandos de aplicação de `window.rs`, sem reescrever a lógica de física e gestos.
- [x] Disponibilizar diagnóstico local limitado e optativo, sem conteúdo de outros aplicativos nem registro de teclas.

**Conclusão:** 50 ciclos consecutivos do Modo Debug sem a falha conhecida, incluindo avanço, retorno e cancelamento; smoke test de gestos e recuperação da bandeja passando. A ausência de reprodução, sozinha, não encerra a investigação da causa.

## Fase 2 — Responsividade e energia

Arquivos principais: `config.rs`, `window.rs` e `gfx.rs`.

- [x] Mover gravação, sincronização de arquivo e tentativas de troca para um único worker de persistência; manter janelas e recursos gráficos na thread da interface.
- [x] Serializar alterações para impedir que uma gravação antiga sobrescreva uma preferência mais nova.
- [x] Preservar a confirmação de persistência: aplicar a mudança confirmada na interface após sucesso, com estado pendente compreensível e erro sem perda silenciosa.
- [x] Agrupar atualizações de posição ainda pendentes quando seguro; manter a gravação após o gesto assentar.
- [x] Definir encerramento com gravação pendente: espera limitada, resultado explícito e preservação do arquivo anterior em falha.
- [x] Suspender animação e passeio quando oculto ou bloqueado por tela cheia; manter somente as verificações necessárias à retomada.
- [x] Evitar despertar o timer de passeio em modo Estátua quando ele não tem trabalho a realizar.

**Conclusão:** arquivo bloqueado e tentativas de gravação não impedem a interface de responder; sequência rápida de mudanças persiste na ordem correta; falhas preservam o arquivo anterior; medições mostram redução de atividade quando oculto, sem regressão relevante nas animações.

## Fase 3 — Monitores e DPI

Arquivos principais: `system.rs`, `window.rs`, `flyout.rs`, `bubble.rs` e `physics.rs`.

Implementação entregue em 23/12/2026, com 115 testes passando, geometria e seletor verificados nas duas telas reais a 96 DPI. A conferência física em DPI misto e a reconexão por cabo ainda impedem considerar toda a fase validada. Veja [evidências e limitações](MONITORES.md).

- [x] Recuperar posições pela interseção com monitores reais, cobrindo os espaços vazios de arranjos em L.
- [x] Calcular o DPI do painel pelo monitor onde ele será aberto.
- [x] Atualizar tamanho e posição de painel e balão ao mudar de monitor ou escala.
- [ ] Validar desconexão/reconexão de monitor, coordenadas negativas e mudanças da área de trabalho.
- [x] Permitir escolher o monitor de residência do pato e recuperar a posição quando ele não estiver disponível.
- [x] Manter o arremesso restrito ao monitor atual nesta entrega; travessia por arremesso exige uma decisão posterior de comportamento.

**Critério de conclusão (conferência física ainda pendente):** pato, balão e painel permanecem visíveis em arranjos lado a lado e em L, com escalas 100%, 125%, 150% e 200%, inclusive após desconexão do monitor de residência.

## Fase 4 — Controle de interrupções

- [x] Adicionar pausa por duração e retomada manual pela bandeja.
- [x] Adicionar modo discreto que suprima falas espontâneas e sons, com indicação do estado.
- [x] Adicionar movimento reduzido, separando animações decorativas das ações necessárias à interação.
- [x] Definir precedência entre pausa, tela cheia, visibilidade, som e movimento reduzido. Oculto e tela cheia vencem; a pausa cala o som mesmo ligado; o que o usuário pede sempre funciona.
- [ ] Respeitar essas preferências em todas as funcionalidades futuras.

**Conclusão:** pausa e retomada funcionam também após suspensão do Windows; nenhuma fala ou som espontâneo atravessa os modos que os suprimem.

## Fase 5 — Roteiros personalizados

- [ ] Definir formato local versionado para título e sequência de perguntas, com limites de tamanho e quantidade.
- [ ] Entregar roteiros iniciais para bug, revisão de código e decisão técnica.
- [ ] Permitir importar, selecionar e remover um roteiro, com prévia e validação antes de salvar.
- [ ] Preservar o roteiro anterior se uma importação falhar; tratar os arquivos como dados, sem executar código.
- [ ] Reutilizar a navegação entre etapas do Modo Debug.
- [x] Manter respostas sem gravação; exportar só por ação explícita (**Copiar como Markdown**, entregue em 24/12/2026).

**Conclusão:** roteiro válido percorre início, retorno e conclusão; arquivo inválido não interrompe o aplicativo; textos longos permanecem legíveis nas escalas suportadas.

## Fase 6 — Pomodoro e lembretes locais

- [ ] Implementar primeiro um timer simples com iniciar, pausar, retomar e cancelar.
- [ ] Adicionar ciclos de foco e descanso com duração configurável.
- [ ] Definir comportamento em suspensão, retomada, mudança de relógio e reinício do aplicativo.
- [ ] Adicionar lembretes locais simples após validar o timer; não incluir recorrência complexa na primeira entrega.
- [ ] Integrar notificações com pausa, modo discreto e tela cheia, evitando uma sequência de avisos atrasados.
- [ ] Disponibilizar estado e controles pela bandeja.

**Conclusão:** timer mantém a duração correta nos cenários definidos, não duplica notificações e respeita as preferências de interrupção; nenhum serviço remoto é necessário.

## Fase 7 — Personalização e idiomas

- [ ] Separar textos da lógica e preparar português e inglês.
- [ ] Definir limites de temas e pacotes locais de falas, preservando contraste e dimensões válidas dos sprites.
- [ ] Criar seleção, prévia e restauração dos recursos originais.

**Conclusão:** mudar idioma ou personalização mantém todos os controles utilizáveis; pacote inválido é recusado sem perder a configuração anterior.

## Critérios comuns a cada entrega

- Formatação, Clippy, testes relevantes e build release passam.
- Mudanças de interface passam pelos fluxos afetados no app real; smoke tests que usam entrada rodam em sessão dedicada.
- Alterações de persistência preservam configurações anteriores e têm migração ou comportamento de compatibilidade documentado.
- Mudanças de timers e renderização são comparadas ao baseline da fase 0.
- README, changelog e backlog refletem o que foi efetivamente entregue e as limitações restantes.
- Nenhuma etapa é considerada concluída somente porque um teste que exige outro ambiente não pôde rodar.

## Fora deste ciclo

Atualização automática, sincronização em nuvem, integração com IA, plugins executáveis, vários patos simultâneos e versões para outros sistemas ficam para uma avaliação posterior.

## Primeiro lote executável

1. [x] Configurar a CI Windows e validar os testes isolados de Registro localmente; aguardar a execução hospedada.
2. [x] Registrar as medições iniciais e disponibilizar cenários repetíveis do Modo Debug; ampliar a matriz de desempenho continua pendente.
3. [ ] Identificar a causa da falha do botão e obter uma regressão reproduzível; preservação dos controles e diagnóstico já implementados.
4. [x] Implementar persistência fora da interface, com fila ordenada e confirmação de sucesso.
5. [x] Suspender trabalho de animação e passeio quando oculto; sonda confirma ausência desses eventos no período oculto.

Esse lote cobre as fases 0–2 e está estimado em 6–11 dias úteis de esforço, sujeito à investigação da falha intermitente.
