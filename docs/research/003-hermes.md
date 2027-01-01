# Hermes: a comunicação mais eficiente entre IAs e sistemas

**Estudo 003** · 1 de janeiro de 2027 · Revisão narrativa da literatura · Continua o [estudo 002, Hypomnemata](002-hypomnemata.md)

> Hermes é, na mitologia grega, o mensageiro dos deuses e o patrono das fronteiras e das trocas.

## Resumo

**Contexto.** MCP, JSON, CLI, HTTP e A2A costumam ser comparados como se fossem alternativas. Eles ocupam camadas diferentes.
**Objetivo.** Identificar onde está o custo da comunicação entre IAs e sistemas e quais escolhas mais o reduzem.
**Método.** Revisão narrativa da especificação do MCP de 28 de julho de 2026, de normas de formato e de artigos até dezembro de 2026.
**Resultados.** (1) O que mais pesa são as idas e voltas pelo modelo e os tokens que ele lê; conversão de JSON e transporte local pesam pouco. (2) Não há vencedor fixo entre MCP e CLI: em um estudo controlado, a razão de custo variou de 0,43 a 29 vezes, e o programa que conduz o agente importou mais. (3) Compor várias operações em uma só chamada economiza quando há repetição ou muitos itens e pode encarecer tarefas simples. (4) O MCP atual não tem sessões: cada pedido se basta. (5) Formatos binários ajudam máquinas, não modelos de linguagem.
**Conclusão.** Para o Personal AI OS, propomos um único programa residente, com um núcleo de operações exposto por MCP e por HTTP com JSON, poucas ferramentas e respostas curtas.

**Palavras-chave:** MCP, JSON-RPC, A2A, CLI, chamada de ferramentas, transporte, interoperabilidade.

## Sumário

1. [Introdução](#1-introdução)
2. [Método](#2-método)
3. [Quatro camadas, quatro decisões](#3-quatro-camadas-quatro-decisões)
4. [Onde está o custo](#4-onde-está-o-custo)
5. [Interface: MCP, CLI, API ou código](#5-interface-mcp-cli-api-ou-código)
6. [O MCP hoje](#6-o-mcp-hoje)
7. [Formato: JSON e as alternativas](#7-formato-json-e-as-alternativas)
8. [Transporte: como os bytes viajam](#8-transporte-como-os-bytes-viajam)
9. [IA com IA](#9-ia-com-ia)
10. [Segurança da comunicação](#10-segurança-da-comunicação)
11. [Síntese para o Personal AI OS](#11-síntese-para-o-personal-ai-os)
12. [Limitações](#12-limitações)
13. [Conclusão](#13-conclusão)
14. [Referências](#referências)

## 1. Introdução

Quando uma IA usa um sistema, há um leitor incomum no meio da conversa: um modelo que paga por palavra lida, demora segundos para responder e às vezes erra o formato. Por isso, o que é eficiente entre dois programas pode não ser eficiente entre um programa e uma IA.

**Perguntas de pesquisa**

- **P1.** Onde se perde mais tempo e dinheiro na comunicação?
- **P2.** Quando usar MCP, linha de comando, API ou código?
- **P3.** JSON é uma boa escolha? Para quem?
- **P4.** O que muda quando uma IA fala com outra IA?

## 2. Método

Revisão **narrativa**, não sistemática. As páginas da especificação do MCP citadas foram consultadas no texto original. Os artigos do arXiv tiveram título e autoria conferidos e foram lidos pelo resumo; em [1], [2] e [3], também por trechos do texto completo. As normas de formato e a documentação do A2A foram lidas em parte, por extração automática.

Marcação: **[C]** comparação controlada ou benchmark de várias abordagens; **[A]** resultado dos autores do próprio sistema ou do fornecedor; **[T]** norma, teoria ou documentação; **[P]** proposta nossa, sem teste.

## 3. Quatro camadas, quatro decisões

```mermaid
flowchart TB
  A["Interface<br/>o que a IA enxerga: ferramentas, comandos, código"]
  B["Protocolo<br/>regras da conversa: MCP, A2A, REST"]
  C["Formato<br/>como a mensagem é escrita: JSON, CBOR, texto"]
  D["Transporte<br/>como os bytes viajam: stdio, HTTP, socket"]
  A --> B --> C --> D
```

"MCP ou JSON?" não é uma escolha: o MCP **usa** JSON. Da mesma forma, um mesmo sistema pode oferecer MCP e linha de comando sobre o mesmo núcleo.

## 4. Onde está o custo

Nossa ordenação, do que mais pesa ao que menos pesa no uso local **[P]**:

| Ordem | Custo | Por quê |
|:-:|---|---|
| 1 | **Idas e voltas pelo modelo** | Cada uma é uma nova geração, que relê ou recupera do cache todo o contexto |
| 2 | **Tokens lidos e escritos** | Definições de ferramentas e respostas longas ocupam contexto |
| 3 | **Idas e voltas pela rede** | Relevantes à distância, pequenas na mesma máquina |
| 4 | **Converter JSON** | Há leitores que processam gigabytes por segundo em um núcleo [4] |

O que sustenta essa ordem:

- Uma comparação entre dois protocolos achou diferenças de até 9,6 vezes na coordenação leve, mas **quase empate** na tarefa completa, em que o modelo domina o tempo [5] **[C]**.
- Na abertura de conversa, o número de idas e voltas domina: com 50 ms de atraso de rede, o MCP antigo levava 230 ms em três idas e voltas; o A2A, 61 ms em uma [1] **[C]**.
- No mesmo estudo, cada capacidade anunciada custa 24 tokens no cartão do A2A e 78 na lista do MCP. Com 200 capacidades, são 15.618 tokens no MCP antes de qualquer trabalho.

**Cuidado ao medir.** Contar tokens não é medir custo. Em um estudo com seis modelos, ignorar o cache **inverteu** o resultado em três deles, e mover o ponto do cache deixou a mesma bateria 3,4 vezes mais barata [6] **[C]**.

## 5. Interface: MCP, CLI, API ou código

### 5.1 MCP ou linha de comando?

A discussão é popular e os números publicados divergem muito. O que os estudos controlados mostram:

| Estudo | Resultado |
|---|---|
| Forment et al. [7]: uma tarefa, sete condutores de agente, cinco modelos | A razão de custo MCP/CLI foi de **0,43 a 29 vezes**, sem padrão estável. O condutor pesou mais. Falhas igualmente comuns, mas mais caras no MCP: 12,9% do gasto, contra 2,2% **[C]** |
| Irugalbandara [3]: um produto, seis tarefas, dois modelos | Aprender a CLI pela ajuda custou **1,6 a 2 vezes mais** que um MCP bem curado. Com uma página de instruções, quase empate nas tarefas encadeadas, no modelo mais forte **[C]** |
| Malik et al. [8]: análise conceitual | CLI é mais eficiente para uma pessoa em uma máquina; MCP atende controle de acesso, isolamento de credenciais e auditoria **[T]** |

Em [3], um servidor MCP gerado automaticamente a partir da CLI, com quatro vezes mais ferramentas, saiu mais caro que o curado.

**Leitura:** a pergunta "MCP ou CLI?" rende menos que "quantas ferramentas, com que descrição e com que resposta?".

### 5.2 Deixar a IA escrever código

Em vez de pedir uma ferramenta por vez, a IA escreve um pequeno programa que chama várias e devolve só o resultado.

| Situação | Efeito |
|---|---|
| Muitos itens em paralelo | Vantagem. Em um teste, a chamada em JSON passou a omitir itens acima de cerca de 70 em um modelo, e o código manteve 100% com 100 itens [2] **[C]** |
| Operação repetida | 36 a 39% mais barato que o MCP curado em duas tarefas [3] **[C]** |
| Catálogo grande | 38% menos tokens de entrada com 75 ferramentas, sem mudança de acerto [9] **[A]** |
| Poucas chamadas | **Pior**: cerca de 8% mais caro com uma ou duas chamadas por rodada [9] **[A]**; o ponto de virada em outro estudo ficou perto de 26 itens [2] **[C]** |

Há um custo menos visível: o código pode esconder até 25 gravações atrás de uma única aprovação [3]. Para um second brain, leitura em lote é tranquila; **escrita em lote precisa mostrar o que vai mudar** **[P]**.

Uma alternativa sem executar código é a própria ferramenta aceitar **vários itens por chamada**: ler cinco memórias de uma vez, em vez de cinco idas e voltas **[P]**.

### 5.3 Ensinar sob demanda

As *Agent Skills* carregam instruções em três níveis: cerca de 100 tokens de nome e descrição sempre, até 5 mil recomendados quando a habilidade é ativada e o resto só se for necessário [10] **[T]**. Uma página curta de instruções pode acompanhar o servidor, no mesmo espírito do que funcionou em [3].

### 5.4 Quando usar cada uma

| Cliente | Interface indicada **[P]** |
|---|---|
| Claude, Codex e outros agentes prontos | MCP |
| Programas e scripts seus | HTTP com JSON |
| Modelos usados por API | Ferramentas do próprio provedor, que chamam o HTTP |
| Você, no terminal | CLI sobre o mesmo núcleo |

## 6. O MCP hoje

A revisão de **28 de julho de 2026** mudou a base do protocolo [11] **[T]**. Muito material anterior está desatualizado.

| Antes | Agora |
|---|---|
| Aperto de mão `initialize` obrigatório | Removido: cada pedido leva versão e capacidades |
| Sessão com `Mcp-Session-Id` | Removida: estado vira um identificador explícito, passado como argumento |
| Servidor podia iniciar pedidos ao cliente | Não pode: responde que **precisa de mais dados**, e o cliente repete o pedido |
| Fluxo interrompido podia ser retomado | Não: é preciso fazer novo pedido |
| Lista de ferramentas sem regra de validade | `ttlMs` e `cacheScope` dizem por quanto tempo e para quem ela vale |

Também recomenda devolver as ferramentas sempre na mesma ordem, para aproveitar o cache do modelo. *Roots*, *Sampling* e *Logging* estão marcados como obsoletos [12]: um projeto novo não deve adotá-los.

**Compatibilidade.** Em novembro de 2026, entre os servidores remotos do registro oficial em que foi possível identificar a versão, cerca de 73% ainda mostravam só o modo antigo [13] **[C]**. Isso mede servidores, não clientes. Antes de implementar, será preciso verificar qual versão o Claude Code e o Codex usam; a especificação prevê servidores que atendem as duas eras.

**Resposta estruturada.** Uma ferramenta pode devolver `structuredContent` e, por compatibilidade, *deveria* repetir o mesmo JSON como texto [14]. Dependendo do cliente, isso pode dobrar os tokens lidos. Para memórias, que já são texto, devolver só texto é mais simples **[P]**.

## 7. Formato: JSON e as alternativas

### 7.1 Quatro usos diferentes

| Uso | Precisa de | Formato indicado **[P]** |
|---|---|---|
| **Programa** | Estrutura sem ambiguidade | JSON |
| **Modelo, lendo** | Poucos tokens, clareza | Texto curto ou JSON enxuto |
| **Modelo, escrevendo** | Formato que ele conhece bem | JSON com esquema |
| **Disco** | Durar, ser recuperável | JSON Lines |

### 7.2 JSON

É um formato simples e universal. Há armadilhas definidas na própria norma [15] **[T]**:

- **Números grandes.** Inteiros só são seguros entre sistemas até 2⁵³ − 1. Identificadores maiores devem ser texto.
- **Nomes repetidos.** O comportamento é imprevisível; o leitor deve recusar.
- **Codificação.** UTF-8, sem marca de ordem de bytes.

O JSON Lines [16] acrescenta a regra de um valor por linha. É o mesmo enquadramento do MCP local: uma mensagem por linha, sem quebras internas [17]. **O formato do registro e o do protocolo podem usar o mesmo leitor.**

Para assinar ou calcular o resumo criptográfico de um JSON, é preciso que os bytes sejam sempre iguais. O JCS [18] define essa forma canônica. Se o sistema guardar e conferir os **bytes originais**, evita a etapa **[P]**.

### 7.3 Binários

O CBOR [19] foi desenhado para código e mensagens pequenos. Entre programas, binários economizam banda e conversão. Para um modelo de linguagem, precisariam virar texto de novo. No uso local, o ganho recai na parte menos importante do custo (seção 4) e se perde a leitura em qualquer editor.

### 7.4 Formatos compactos para IA

O estudo 002 já mostrou resultados mistos: TOON reduziu até 18% dos tokens com perda de 9 pontos de acerto [20] **[C]**, e outro trabalho não achou diferença significativa de acerto entre quatro formatos [21] **[C]**. Uma exceção promissora é compactar a **definição das ferramentas**: o TSCG relata de 52 a 57% de economia e grandes ganhos em modelos pequenos [22] **[A]**. Uma descrição curta, escrita à mão, busca o mesmo efeito.

### 7.5 Obrigar a IA a seguir um formato

Motores de geração restrita garantem que a saída respeite um esquema [23][24]. Há um porém: exigir formato rígido **enquanto** a IA raciocina reduziu o acerto em tarefas de raciocínio em um estudo de 2024 [25] **[C]**. A regra prática é pensar livremente e estruturar só o resultado final.

Seguir o esquema também não garante que o conteúdo esteja certo. O servidor valida tudo, sempre.

## 8. Transporte: como os bytes viajam

O MCP define dois transportes padrão, com o mesmo significado de mensagens [26] **[T]**:

| | **stdio** | **Streamable HTTP** |
|---|---|---|
| Como funciona | O cliente abre o servidor como subprocesso | Cada mensagem é um POST |
| Vários clientes | Um processo por cliente | Um processo atende todos |
| Configuração | Mínima | Endereço, porta e autenticação |
| Rede | Não usa | Usa, mesmo que local |

Não encontramos medição independente e reproduzível de latência entre os dois; os números que achamos vinham de blogs e fóruns e se contradiziam. Eles ficaram fora deste estudo.

Um detalhe importa muito para nós: com stdio, **cada IA abriria sua própria cópia do programa**. Três IAs seriam três processos disputando o mesmo arquivo e três pedidos de senha. A norma diz que o enquadramento do stdio funciona igual sobre sockets locais [17], o que permite uma solução mista:

```mermaid
flowchart LR
  C[Claude Code] -- HTTP local --> S(("Programa residente<br/>cofre aberto uma vez"))
  X[Codex] -- HTTP local --> S
  O["Cliente que só fala stdio"] -- stdio --> P["Ponte mínima"] -- socket local --> S
  A[Scripts e APIs] -- "HTTP com JSON" --> S
  S --> R[("Registro cifrado")]
```

**Resposta única ou contínua?** No HTTP do MCP, o servidor escolhe, a cada pedido, entre um JSON único e um fluxo de eventos [27]. Consultas de memória são curtas: o JSON único basta e simplifica o código **[P]**.

## 9. IA com IA

### 9.1 Protocolos

A documentação do A2A resume a diferença: o MCP é **vertical**, liga o agente às suas ferramentas; o A2A é **horizontal**, liga agentes entre si [28] **[T]**. O A2A tem cartão de apresentação, tarefas com estados e colaboração sem que um agente conheça o interior do outro [29].

Uma comparação prática concluiu que o MCP dá conta de coordenação simples com implementação mais leve, e o A2A oferece mais recursos nativos com complexidade bem maior [30] **[T]**. No ProtocolBench, a escolha entre protocolos de agentes mudou o tempo total em até 36,5% em um dos cenários [31] **[C]**.

### 9.2 Memória compartilhada como comunicação

Há um caminho mais simples, que o projeto já oferece: uma IA **escreve** e a outra **lê**. Não precisam estar ligadas ao mesmo tempo, nem conhecer uma à outra, e a pessoa consegue ler tudo. É adequado para decisões, estado do trabalho e passagem de tarefa; não serve para diálogo em tempo real **[P]**.

### 9.3 Além do texto

Modelos podem trocar representações internas em vez de palavras. Um levantamento organiza 18 métodos [32]. O *Cache-to-Cache* relata ganho de 3,1 a 5,4% sobre a troca por texto, com latência média 2,5 vezes menor [33] **[A]**; outro, ser 8,5 vezes mais rápido que texto [34] **[A]**.

Não serve ao projeto hoje. Exige acesso ao interior dos modelos, que os serviços comerciais não oferecem, adaptadores treinados para cada par, e produz uma conversa que **ninguém consegue ler ou auditar**.

## 10. Segurança da comunicação

Um servidor "só local" ainda pode ser alcançado por uma página aberta no navegador. A especificação trata disso [27] **[T]**:

- **validar a origem** de toda conexão e recusar as inválidas;
- **escutar só em 127.0.0.1**, nunca em todas as interfaces;
- **autenticar** todas as conexões.

Outros pontos:

- Descrições de ferramentas e respostas são textos que entram no modelo. Um levantamento sobre MCP cataloga 16 cenários de ameaça [35].
- As anotações que dizem que uma ferramenta é "só de leitura" não são confiáveis se o servidor não for [14]. Quem decide o que é permitido é o nosso servidor, não a promessa do cliente.
- Se a resposta se perder, a operação **pode já ter acontecido** [14]. Gravações devem aceitar uma chave do cliente para que a repetição não duplique a memória **[P]**.
- Cada IA deve ter credencial própria. Assim, sabe-se quem gravou, e uma pode ser bloqueada sem afetar as outras **[P]**.

## 11. Síntese para o Personal AI OS

Hipótese de projeto **[P]**.

| Camada | Escolha | Motivo | Confiança |
|---|---|---|---|
| Arquitetura | Um programa residente, um cofre aberto | Evita cópias e várias senhas | Alta |
| Protocolo para IAs | MCP 2026-07-28, com modo antigo se os clientes exigirem | Padrão comum a Claude e Codex | Alta |
| Protocolo para programas | HTTP com JSON, mesmas operações | Qualquer linguagem usa | Alta |
| Interface | 5 ferramentas, leitura de vários itens por chamada | Menos tokens e menos idas e voltas | Média |
| Formato de troca | JSON em UTF-8, identificadores como texto | Universal, mesmo leitor do registro | Alta |
| Formato lido pela IA | Texto curto, ordem fixa | Economia e cache | Média |
| Transporte | HTTP em 127.0.0.1; ponte stdio opcional | Vários clientes ao mesmo tempo | Alta |
| IA com IA | Memória compartilhada; A2A só se surgir necessidade | Simples e auditável | Média |

### Duas consequências

**Zero dependências.** HTTP/1.1, JSON e JSON-RPC são textos e cabem em Rust puro. São também leitores de entrada não confiável: vão precisar de limites de tamanho e profundidade e de testes com entradas malformadas.

**Cofre fechado.** Como o MCP não tem sessão, estar desbloqueado é um estado do **programa**, não da conversa. Com o cofre fechado, o servidor responde um erro claro que a IA possa repassar: "o cofre está bloqueado, abra o aplicativo". A senha **nunca** deve passar pela IA: ela ficaria no contexto e possivelmente no histórico do provedor.

### Hipóteses a testar

- **H9.** Ler vários itens por chamada reduz as idas e voltas em pelo menos 30% em tarefas de retomada de projeto.
- **H10.** As definições das cinco ferramentas cabem em 600 tokens sem perda de acerto na escolha.
- **H11.** Conversão e transporte local somados ficam abaixo de 1% do tempo total de uma tarefa.

Os limiares são metas nossas, não resultados da literatura.

## 12. Limitações

- Revisão narrativa, sujeita a viés de seleção; a maioria dos artigos foi lida pelo resumo.
- A ordenação de custos da seção 4 é uma síntese nossa. Nenhum estudo mediu as quatro parcelas juntas.
- Muitos trabalhos são *preprints*; vários usam um só produto, uma só tarefa ou um só fornecedor.
- Não verificamos qual versão do MCP os clientes que você usa implementam.
- O assunto muda rápido: a base do MCP foi alterada há cinco meses.

## 13. Conclusão

**P1.** O maior custo está nas idas e voltas pelo modelo e nos tokens; o menor, em converter JSON.
**P2.** MCP para agentes prontos, HTTP para programas, CLI para a pessoa. Código compensa em lotes, não em chamadas avulsas.
**P3.** Sim, JSON é a escolha certa entre programas. Para a IA ler, menos texto vale mais que outro formato.
**P4.** Para este projeto, uma memória comum resolve a maior parte da comunicação entre IAs.

Em uma frase: **menos idas e voltas, poucas ferramentas, respostas curtas e um só programa no centro.**

## Referências

1. Varshney, P. *The Cost of Saying Hello: An Empirical Study of Handshake Overhead in AI Agent Communication Protocols*. arXiv:2610.30151, 2026. <https://arxiv.org/abs/2610.30151>
2. Patel, I.; Sen, S.; Lumer, E. et al. *The Bitter Lesson of Tool Calling*. arXiv:2608.06370, 2026. <https://arxiv.org/abs/2608.06370>
3. Irugalbandara, C. *CLI-First Development for AI Agents: An Experience Report Comparing CLI and MCP*. arXiv:2612.25155, 2026. <https://arxiv.org/abs/2612.25155>
4. Langdale, G.; Lemire, D. *Parsing Gigabytes of JSON per Second*. arXiv:1902.08318, 2019. <https://arxiv.org/abs/1902.08318>
5. Sinha, R.; Das, A.; Babu, A. A. et al. *The Cost of a Hop: Benchmarking NLIP and A2A*. arXiv:2610.04053, 2026. <https://arxiv.org/abs/2610.04053>
6. Reischl, M.; Feurer, A. *Six Pitfalls in Measuring the Cost of Coding Agents: Evidence from a Cross-provider Study of Code Mode*. arXiv:2612.15434, 2026. <https://arxiv.org/abs/2612.15434>
7. Forment, M. A.; Guerrero, M. J. C.; García-Peñalvo, F. J. et al. *The Scaffolding Matters More Than the Interface: A Controlled Comparison of MCP and CLI Tool Use Across Seven Agent Scaffoldings, Five Language Models, and One Software Task*. arXiv:2608.08654, 2026. <https://arxiv.org/abs/2608.08654>
8. Malik, A.; Talasu, N.; Klemick, B. et al. *MCP vs CLI for AI Agents: A Comparative Analysis of Tool Integration Strategies for Autonomous Systems*. arXiv:2610.30157, 2026. <https://arxiv.org/abs/2610.30157>
9. Anthropic. *Programmatic tool calling*. Consultado em 1 jan. 2027. <https://platform.claude.com/docs/en/agents-and-tools/tool-use/programmatic-tool-calling>
10. Agent Skills. *Specification*. Consultado em 1 jan. 2027. <https://agentskills.io/specification>
11. Model Context Protocol. *Key Changes, 2026-07-28*. Consultado em 1 jan. 2027. <https://modelcontextprotocol.io/specification/2026-07-28/changelog>
12. Model Context Protocol. *Deprecated Features, 2026-07-28*. Consultado em 1 jan. 2027. <https://modelcontextprotocol.io/specification/2026-07-28/deprecated>
13. Wang, Z.; Zhu, G.; Chen, X. et al. *Remote MCP Endpoints After the Stateless Revision: Compatibility and Protocol-Era Transitions*. arXiv:2611.41880, 2026. <https://arxiv.org/abs/2611.41880>
14. Model Context Protocol. *Tools, 2026-07-28*. Consultado em 1 jan. 2027. <https://modelcontextprotocol.io/specification/2026-07-28/server/tools>
15. Bray, T. (ed.) *The JavaScript Object Notation (JSON) Data Interchange Format*. RFC 8259, 2017. <https://www.rfc-editor.org/rfc/rfc8259.html>
16. JSON Lines. *JSON Lines*. Consultado em 1 jan. 2027. <https://jsonlines.org/>
17. Model Context Protocol. *stdio, 2026-07-28*. Consultado em 1 jan. 2027. <https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio>
18. Rundgren, A.; Jordan, B.; Erdtman, S. *JSON Canonicalization Scheme (JCS)*. RFC 8785, 2020. <https://www.rfc-editor.org/rfc/rfc8785.html>
19. Bormann, C.; Hoffman, P. *Concise Binary Object Representation (CBOR)*. RFC 8949, 2020. <https://www.rfc-editor.org/rfc/rfc8949.html>
20. Kutschka, L.; Geiger, B. *Notation Matters: A Benchmark Study of Token-Optimized Formats in Agentic AI Systems*. arXiv:2605.29676, 2026. <https://arxiv.org/abs/2605.29676>
21. McMillan, D. *Structured Context Engineering for File-Native Agentic Systems: Evaluating Schema Accuracy, Format Effectiveness, and Multi-File Navigation at Scale*. arXiv:2602.05447, 2026. <https://arxiv.org/abs/2602.05447>
22. Sakizli, F. *TSCG: Deterministic Tool-Schema Compilation for Agentic LLM Deployments*. arXiv:2605.04107, 2026. <https://arxiv.org/abs/2605.04107>
23. Dong, Y.; Ruan, C. F.; Cai, Y. et al. *XGrammar: Flexible and Efficient Structured Generation Engine for Large Language Models*. arXiv:2411.15100, 2024. <https://arxiv.org/abs/2411.15100>
24. Geng, S.; Cooper, H.; Moskal, M. et al. *JSONSchemaBench: A Rigorous Benchmark of Structured Outputs for Language Models*. arXiv:2501.10868, 2025. <https://arxiv.org/abs/2501.10868>
25. Tam, Z. R.; Wu, C.; Tsai, Y. et al. *Let Me Speak Freely? A Study on the Impact of Format Restrictions on Performance of Large Language Models*. arXiv:2408.02442, 2024. <https://arxiv.org/abs/2408.02442>
26. Model Context Protocol. *Transports, 2026-07-28*. Consultado em 1 jan. 2027. <https://modelcontextprotocol.io/specification/2026-07-28/basic/transports>
27. Model Context Protocol. *Streamable HTTP, 2026-07-28*. Consultado em 1 jan. 2027. <https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http>
28. A2A Protocol. *A2A and MCP*. Consultado em 1 jan. 2027. <https://a2a-protocol.org/latest/topics/a2a-and-mcp/>
29. A2A Protocol. *Specification*. Consultado em 1 jan. 2027. <https://a2a-protocol.org/latest/specification/>
30. Predoaia, I.; Vu, T. M.; Barmpis, K. et al. *A Comparative Study of MCP and A2A for Inter-Agent Coordination in LLM-Based Systems*. arXiv:2607.23884, 2026. <https://arxiv.org/abs/2607.23884>
31. Du, H.; Su, J.; Li, J. et al. *ProtocolBench: Which LLM MultiAgent Protocol to Choose?*. arXiv:2510.17149, 2025. <https://arxiv.org/abs/2510.17149>
32. Liu, Y. *Beyond tokens: a unified framework for latent communication in LLM-based multi-agent systems*. arXiv:2606.05711, 2026. <https://arxiv.org/abs/2606.05711>
33. Fu, T.; Min, Z.; Zhang, H. et al. *Cache-to-Cache: Direct Semantic Communication Between Large Language Models*. arXiv:2510.03215, 2025. <https://arxiv.org/abs/2510.03215>
34. Rossi, M.; Raghunath, P.; Wu, E. *Latent Cache Flow: Model-to-Model Communication Without Text*. arXiv:2605.22863, 2026. <https://arxiv.org/abs/2605.22863>
35. Hou, X.; Zhao, Y.; Wang, S. et al. *Model Context Protocol (MCP): Landscape, Security Threats, and Future Research Directions*. arXiv:2503.23278, 2025. <https://arxiv.org/abs/2503.23278>
