# Desempenho e validação do primeiro lote

Registro de 23/12/2026. Este documento distingue medições locais, verificações automatizadas e validações ainda pendentes. A falha intermitente histórica do Modo Debug continua aberta: não foi reproduzida em 50 ciclos antes das alterações, portanto passar nas repetições posteriores não comprova sua correção.

## O que mudou

- Um worker recebe intenções de alteração, grava a configuração atomicamente e devolve o resultado. As preferências confirmadas só mudam na interface após sucesso; não há gravação, sincronização de arquivo ou espera de retry no callback da janela.
- A fila comporta até 64 pedidos aguardando, além do pedido em execução. Posições consecutivas ainda na fila são agrupadas, sem atravessar uma alteração de preferência ou reposicionamento explícito.
- Ao sair normalmente, a janela continua processando eventos até receber os resultados. Se a espera ultrapassar dois segundos, informa o usuário e permanece aberta; um erro de gravação também cancela a saída. Encerramento forçado não oferece essa garantia.
- Animação e passeio param quando oculto, inclusive por tela cheia. O modo Estátua mantém as animações ociosas, mas dispensa o timer de comportamento autônomo.
- Comandos e seus efeitos foram extraídos para `src/commands.rs`. Janelas e recursos gráficos continuam na thread da interface.
- Os controles do balão são preservados por identificador de ação. Acrescentar Voltar ou renomear Próxima não destrói o controle de fechar que um leitor de tela possa estar consultando.
- Criação da janela, entrada na bandeja, recebimento de mensagens e apresentação gráfica têm verificações adicionais de falha. O registro do ícone é idempotente, inclusive ao repetir o aviso `TaskbarCreated`.

## Como reproduzir

Com o Jorge fechado, em PowerShell na raiz do projeto:

```powershell
cargo fmt -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
powershell -NoProfile -ExecutionPolicy Bypass -File tools/runtime-check.ps1 -CheckPersistence
```

A política de execução acima vale somente para o processo do script. Não altera a política permanente do Windows. A sonda abre o Jorge com APPDATA temporário e chave de Registro isolada e confere as entradas reais de inicialização ao terminar. Não usa teclado nem mouse.

Para coletar também eventos de timer, etapas do Debug e duração de desenho:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/runtime-check.ps1 -Cycles 50 -SampleSeconds 5 -CheckPersistence -Diagnostics -OutputPath target/runtime-diagnostics.json
powershell -NoProfile -ExecutionPolicy Bypass -File tools/security-check.ps1
```

O JSON inclui ambiente, identificação do executável e medidas por cenário. Com `-Diagnostics`, o arquivo `.log` correspondente contém os eventos limitados do app. Os dados ficam em `target`, que não é versionado; a configuração temporária e a chave de teste são removidas. Para comparar consumo normal, repita a sonda **sem** `-Diagnostics`, usando a mesma máquina, escala, executável release e duração.

A CI em `.github/workflows/windows.yml` executa formatação, Clippy, testes e build release em Windows para GNU e MSVC. Os testes comuns usam `--skip config::registry_tests`; os 14 testes de integração com Registro são executados numa etapa própria, sem serem considerados opcionais. `cargo test --locked` local continua rodando a suíte completa.

## O que a sonda verifica

1. Cinquenta ciclos alternando cancelamento e conclusão do Debug, com avanço e retorno por UI Automation. Cada ciclo começa com fala e pulinho, exercitando a sobreposição com animação ainda ativa.
2. Repetição do aviso de bandeja e detecção de caixas de erro do aplicativo.
3. Consumo e resposta em repouso Estátua, falas/pulinhos repetidos, oculto e modo Explorador.
4. Com `-CheckPersistence`, leitura do arquivo impedindo temporariamente sua substituição: a interface deve continuar respondendo em menos de 100 ms e salvar após a liberação.
5. Onze alternâncias rápidas de som seguidas imediatamente de Sair: o arquivo após a saída deve refletir todas as mudanças aceitas.
6. Com diagnóstico, ausência de timers de animação e passeio durante a amostra oculta.

O teste de contenção libera o arquivo antes de esgotar as tentativas de gravação. Os testes Rust complementam isso verificando falha de persistência, preservação do arquivo anterior, ordenação de alterações e agrupamento de posições.

## Ambiente de referência

- Windows reportado pelo sistema: `10.0.26300.0`, x64.
- CPU reportada: AMD64 Family 25 Model 80, 12 processadores lógicos.
- Rust `1.98.1`, host `x86_64-pc-windows-gnu`; build release com `Cargo.lock`.
- DPI do sistema: 96, dois monitores conectados. Isso não valida escalas diferentes nem todas as disposições de monitores.

## Resultados locais

A última rodada com diagnóstico completou **50 ciclos**, o teste de arquivo bloqueado e a saída após **11 alterações rápidas**. A resposta máxima medida durante o bloqueio foi **0,258 ms**. Formatação, Clippy, build release e os **111 testes Rust** passaram. O `security-check.ps1` passou e confirmou que as entradas reais do Jorge na inicialização permaneceram intactas.

| Cenário | CPU de um núcleo | Memória privada máxima | Objetos GDI | Resposta máxima | Eventos de animação/passeio |
|---|---:|---:|---:|---:|---:|
| Estátua em repouso | 0.000% | 5.20 MiB | 13–13 | 0.312 ms | 7 |
| Falas e pulinhos | 0.308% | 5.17 MiB | 13–13 | 1.273 ms | 210 |
| Oculto | 0.000% | 5.17 MiB | 13–13 | 0.439 ms | 0 |
| Explorador | 0.000% | 5.17 MiB | 13–13 | 0.147 ms | 31 |

Foram registradas 248 amostras de desenho do pato, com P95 de **0.468 ms** e máximo de **0.670 ms**. Os eventos de repouso incluem piscar/respirar; o modo Estátua não desliga essas animações. A amostra oculta teve **zero** eventos dos timers 1, 2 e 4; o polling de tela cheia permanece ativo.

O levantamento inicial, antes da implementação e sem diagnóstico, registrou 13 objetos GDI e cerca de 4,95–5,02 MiB de memória privada nos quatro cenários. Tanto antes quanto depois o consumo de CPU foi pequeno demais para sustentar uma conclusão estatística com amostras tão curtas.

Rodada: `2026-12-23T00:43:52.1511807-03:00`. SHA-256 do release medido: `0A173052F0F4EBB9E498AAA9385F7DC7A42D8F345944F715665AD61EE0B9E131`.

A CI foi **configurada**, mas não executada no GitHub nesta sessão. Os resultados acima são da máquina local com GNU. Nenhum smoke que usa teclado ou mouse foi executado neste lote.

## Como interpretar as métricas

CPU é a fração de **um núcleo** ocupada pelo processo, calculada pelo tempo de CPU durante a amostra. Não é normalizada pelos 12 processadores lógicos. Zero significa que a amostra não detectou aumento mensurável, não ausência absoluta de consumo.

Memória representa bytes privados, não o conjunto de trabalho mostrado por algumas ferramentas. Objetos GDI são contados no processo. A resposta é o tempo de uma mensagem `WM_NULL`, não o tempo completo entre um clique e a percepção visual da mudança.

`render_us` mede o trabalho de composição e envio do quadro do pato, incluindo `UpdateLayeredWindow`. `active_dt_us` registra o intervalo entre callbacks ativos. Esses números não medem o instante em que o compositor apresenta a imagem no monitor e não comprovam uma taxa fixa de 60 FPS.

As amostras iniciais tiveram três segundos por cenário; a rodada com diagnóstico usa cinco. Há diferenças de duração, instrumentação e aquecimento, portanto os números são referências de investigação, sem conclusão estatística de ganho de CPU. Explorador pode permanecer parado durante a amostra, pois seu comportamento é temporizado; o cenário de falas/pulinhos é o exercício explícito de movimento.

## Metas para ampliar o baseline

As metas abaixo são propostas de aceitação, ainda sem validação prolongada:

| Medida | Meta inicial | Procedimento |
|---|---|---|
| Resposta durante contenção de arquivo | Menos de 100 ms | Sonda de persistência e testes de disco |
| Desenho do pato | P95 abaixo de 2 ms | Diagnóstico em animação, com escala registrada |
| Memória privada | Abaixo de 10 MiB no cenário padrão | Cinco rodadas de 60 s, sem diagnóstico |
| CPU em repouso | Mediana abaixo de 1% de um núcleo | Cinco rodadas de 60 s, sem diagnóstico |
| Recursos GDI | Sem crescimento sustentado | Dez minutos repetindo interações, comparando repouso inicial e final |
| Trabalho oculto | Zero timers de animação/passeio | Sonda com diagnóstico; polling de tela cheia permanece ativo |

Ainda faltam medições de bateria, sessões longas e escalas 125%, 150% e 200%; validação MSVC local/CI hospedada; smoke completo com teclado e gestos; tela cheia real e reinício real do Explorer. As etapas futuras do [roadmap](ROADMAP.md) continuam dependentes dessas evidências.


## Continuação — monitores e DPI

A etapa seguinte acrescentou escolha de residência, recuperação por áreas reais e reflow de escala. A suíte passou a **115 testes**. A sonda confirmou geometria nas duas telas a 96 DPI, incluindo coordenadas negativas, e escolheu uma tela diferente da atual por UI Automation, persistindo a preferência. O teste de segurança passou novamente.

Nesta rodada o Windows sinalizou estado ocupado e ocultou o Jorge. Os ciclos visuais de Debug não foram considerados aprovados; a execução usou explicitamente `-GeometryOnly`. Essa opção também permite testar persistência enquanto o pato está oculto. A sonda preserva o diagnóstico em caso de falha e relata o estado de notificação do Windows.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/runtime-check.ps1 -CheckMonitors -GeometryOnly -CheckMonitorPicker -CheckPersistence -Diagnostics -OutputPath target/runtime-monitors.json
```

`-CheckMonitorPicker` abre brevemente o menu nativo do processo temporário e invoca um item; pode ativar a janela de teste, mas não gera entrada de teclado ou mouse. A execução sem essa opção mantém os testes de geometria sem abrir o seletor. A conferência física de escalas diferentes e reconexão de cabo continua pendente. [Detalhes de monitores e limites](MONITORES.md).
