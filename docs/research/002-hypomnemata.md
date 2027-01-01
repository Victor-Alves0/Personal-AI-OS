# Hypomnemata: como as IAs podem salvar e usar memórias e dados com eficiência

**Estudo 002** · 1 de janeiro de 2027 · Revisão narrativa da literatura · Continua o [estudo 001, Mnemósine](001-mnemosine.md)

> *Hypomnemata* eram, na Grécia antiga, cadernos de anotações para uso próprio: registros feitos para serem relidos e postos em prática.

## Resumo

**Contexto.** O estudo 001 tratou de quais memórias existem e como representá-las. Falta saber como uma IA deve gravá-las e, depois, usá-las.
**Objetivo.** Identificar as formas de salvar e de utilizar memórias e dados que dão mais acerto por token, chamada e segundo gastos.
**Método.** Revisão narrativa de artigos até dezembro de 2026 e da documentação oficial de Anthropic e OpenAI.
**Resultados.** (1) Gravar o texto original não exige nenhuma chamada de IA e preserva o que as extrações perdem. (2) Dar à IA uma busca por palavras que ela mesma controla sobre o registro bruto rivalizou com estruturas bem mais caras em vários estudos. (3) Entregar memória o tempo todo foi pior que entregar na hora certa. (4) Mudar o começo do contexto invalida o cache do que vem depois e pode custar várias vezes mais. (5) Perguntas de contagem e soma devem ser calculadas, não lembradas: sistemas de busca acertaram de 6 a 43%, contra 99% do cálculo sobre dados tipados.
**Conclusão.** A forma mais eficiente, segundo esta evidência, é **gravar barato, buscar sob demanda, entregar pouco e calcular em vez de ler**. A combinação ainda precisa ser testada no projeto.

**Palavras-chave:** memória de agentes, recuperação sob demanda, orçamento de contexto, cache de prompt, MCP, dados estruturados.

## Sumário

1. [Introdução](#1-introdução)
2. [Método](#2-método)
3. [O que é ser eficiente](#3-o-que-é-ser-eficiente)
4. [Salvar](#4-salvar)
5. [Usar](#5-usar)
6. [Dados não são memórias](#6-dados-não-são-memórias)
7. [A interface com as IAs](#7-a-interface-com-as-ias)
8. [Usar bem: quando a memória atrapalha](#8-usar-bem-quando-a-memória-atrapalha)
9. [Síntese para o Personal AI OS](#9-síntese-para-o-personal-ai-os)
10. [Limitações](#10-limitações)
11. [Conclusão](#11-conclusão)
12. [Referências](#referências)

## 1. Introdução

Um modelo de linguagem não se lembra de nada entre duas chamadas. Tudo o que ele "sabe" sobre a pessoa precisa chegar pelo contexto, e cada token ali custa dinheiro, tempo e atenção.

Aumentar o contexto não resolve. Modelos usam pior o que está no meio de textos longos [1]. Um estudo com 18 modelos observou que o desempenho fica menos confiável conforme a entrada cresce; em perguntas do LongMemEval, entregar cerca de 300 tokens relevantes foi melhor que entregar os 113 mil do histórico completo [2] **[C]**.

**Perguntas de pesquisa**

- **P1.** Quem deve gravar, quando, e o quê?
- **P2.** Como a IA deve encontrar o que precisa?
- **P3.** Quanto entregar, em que posição e em que formato?
- **P4.** O que muda quando são dados, e não lembranças?

## 2. Método

Revisão **narrativa**, não sistemática. Os artigos do arXiv tiveram título e autoria conferidos na página de cada um e foram lidos pelo resumo; em [14], [22] e [32], também por trechos do texto completo. Das documentações [26], [27], [37] e [38], os pontos citados foram conferidos no texto original. Os textos [2], [12], [35], [36], [39] e [40] foram lidos por extração automática do conteúdo.

A marcação é a do estudo 001: **[C]** comparação controlada ou benchmark de várias abordagens; **[A]** resultado dos autores do próprio sistema ou do fornecedor; **[T]** teoria, levantamento ou documentação; **[P]** proposta nossa, sem teste.

## 3. O que é ser eficiente

Acertar sozinho não basta; gastar pouco também não. Propomos medir o ciclo inteiro **[P]**:

```text
custo total = gravar + organizar + (buscar + ler) × número de consultas
```

| Medida | Pergunta |
|---|---|
| Acerto | A tarefa foi resolvida? |
| Tokens lidos | Quanto contexto foi ocupado? |
| Chamadas de IA | Quantas para gravar e quantas para buscar? |
| Latência | Quanto a pessoa esperou? |
| Erro por memória | A lembrança *piorou* a resposta? |

A fórmula explica por que não existe resposta única: organizar muito só compensa se a mesma informação for consultada várias vezes. Um levantamento experimental com 12 sistemas chegou a conclusão compatível: nenhuma arquitetura domina em todos os cenários, e a manutenção localizada é mais econômica que reorganizar tudo [10] **[C]**.

## 4. Salvar

### 4.1 Quem decide gravar

| Modo | Vantagem | Risco |
|---|---|---|
| **A pessoa pede** ("lembre disso") | Intenção clara, pouco ruído | Muita coisa se perde |
| **A IA decide**, por uma ferramenta | Capta o que é relevante na tarefa | Esquece de gravar, ou grava demais |
| **Automático**, por evento da sessão | Não depende de ninguém lembrar | Grava ruído e dados sensíveis |

Recomendamos combinar os três, com papéis diferentes **[P]**: a captura automática guarda o *registro da sessão*; a IA e a pessoa criam *memórias*. Assim, uma falha de julgamento da IA não destrói a informação.

### 4.2 Quando gravar

- **Na hora:** pedidos explícitos, correções e decisões. Outra IA pode precisar disso no minuto seguinte.
- **Depois, em segundo plano:** resumos, junção de repetidas, ligações. O LightMem [6] separa a consolidação do uso e relata redução de até 38 vezes no total de tokens frente às bases comparadas **[A]**. O Auto-Dreamer [46] segue a mesma separação.
- **Antes de uma interrupção:** a instrução oficial da ferramenta de memória da Anthropic manda assumir que o contexto pode ser reiniciado a qualquer momento [38]. O progresso precisa ser salvo *durante* o trabalho, não só no fim.

### 4.3 O que gravar

O problema de extrair fatos na entrada é decidir o que importa **antes de conhecer a pergunta**. O ProMem [5] aponta isso e um segundo defeito: sem verificação, erros de extração permanecem **[T]**.

| Abordagem | Chamadas de IA para gravar | Evidência |
|---|:-:|---|
| Texto original | 0 | Iguala ou supera fatos e resumos com busca híbrida [18] **[C]**; 67,4% contra 45,4% no LongMemEval-S [3] **[C]** |
| Fatos extraídos | 1 ou mais | Vantagem quando o contexto é farto [4] **[C]** |
| Original **e** derivados | 1 ou mais, podendo ser adiadas | Somar artefatos ao original não custou acerto detectável [3] **[C]** |

Em [4], gravar o texto bruto custou 3.061 vezes menos que extrair.

**Portanto:** grave sempre o original e trate a extração como etapa opcional e adiável.

### 4.4 Como atualizar

Uma formulação comum dá à IA quatro operações: adicionar, atualizar, apagar e não fazer nada; o Memory-R1 [7] treina modelos para escolher entre elas. Há dois perigos conhecidos:

- **Reescrever em ciclos.** O ACE [8] chama de *colapso de contexto* a erosão de detalhes por reescritas sucessivas e a evita com acréscimos incrementais **[A]**.
- **Juntar sem conferir.** O MEMOIR [9] verifica se a evidência sobrevive antes de fundir memórias e não observou perda em 100 fusões auditadas **[A]**.

Para várias IAs gravando ao mesmo tempo, acrescentar é mais seguro que editar: duas gravações simultâneas não se sobrepõem. Uma substituição deve citar qual registro substitui, e ser recusada se ele já tiver sido substituído **[P]**.

### 4.5 Como preparar para ser encontrado

- **Unidade pequena e completa.** Indexar por proposições, frases que se entendem sozinhas, superou indexar por passagens [11] **[C]**.
- **Contexto junto do trecho.** "Ele aprovou o valor" não diz quem nem qual. Acrescentar contexto a cada trecho reduziu as falhas de busca de 5,7% para 3,7%; com busca por palavras, para 2,9%; com reordenação, para 1,9% [12] **[A]**. O *late chunking* [13] busca efeito parecido sem gerar texto.
- **Datas absolutas.** "Ontem" perde o sentido amanhã. Grave a data calculada, sem apagar a frase original **[P]**.

A mesma IA que grava já conhece a situação. Pedir que ela inclua título, assunto e data na própria gravação evita uma segunda chamada só para contextualizar **[P]**.

## 5. Usar

### 5.1 Quatro formas de entregar memória

| Forma | Como funciona | Boa para | Custo |
|---|---|---|---|
| **Pré-carregar** | Cartão curto no início da sessão | Identidade, preferências, projeto atual | Fixo e pequeno, se for curto |
| **Sob demanda** | A IA chama uma ferramenta de busca | A maioria das perguntas | Só quando precisa, mais uma ida e volta |
| **Proativa** | O sistema lembra a IA na hora certa | Intenções, avisos, erros repetidos | Exige decidir quando interromper |
| **Por cálculo** | A IA consulta ou executa algo sobre os dados | Contar, somar, filtrar | Muito baixo em tokens |

A Anthropic descreve essa combinação como estratégia híbrida: um pouco de dados no início e o restante *just-in-time*, a partir de referências leves como caminhos e consultas salvas [40] **[T]**.

### 5.2 Quando buscar

Buscar sempre não é neutro. O Self-RAG [20] parte da observação de que incluir um número fixo de trechos, sem avaliar se são necessários, pode piorar a resposta. O Adaptive-RAG [21] escolhe entre não buscar, buscar uma vez ou buscar em etapas conforme a complexidade.

Em tarefas longas, um agente de memória que **decide se fala ou fica calado** melhorou o acerto em 8,3 e 6,8 pontos em dois benchmarks. A intervenção seletiva superou expor o banco inteiro, lembrar sempre e a busca comum [22] **[A]**. O ProactAgent [23] trata a busca como uma ação aprendida e relata mais de 33% de redução nas rodadas de interação **[A]**.

Para intenções futuras, lembrar não é o mesmo que agir na hora certa; o Pro-Memory [24] separa guardar a intenção de decidir quando ela se aplica.

### 5.3 Como buscar

Este é o achado mais útil da revisão para um projeto sem dependências:

| Estudo | O que comparou | Resultado | |
|---|---|---|:-:|
| Sen et al. [14] | Busca literal (*grep*) e vetorial em quatro ambientes de agente, com 116 perguntas | A literal acertou mais, em geral. O ambiente também pesou muito | **[C]** |
| ReFind [15] | Busca por palavras controlada pela IA, sem estrutura semântica, e sistemas de memória | 58,2 de acerto médio, contra 53,2 do HippoRAG 2 | **[A]** |
| GrepMem [16] | Registro em texto com expressões regulares e cinco formas de gerir contexto | 95 a 97% no ContextBench; no máximo 21% nas que perdem informação. O modelo foi treinado para a tarefa | **[A]** |
| AutoMEM [17] | Oito sistemas e um agente com arquivos de texto, em cinco cenários | O agente com arquivos teve a melhor posição geral | **[A]** |

O ponto comum não é o *grep*, e sim o **controle**: a IA tenta, lê, reformula e tenta de novo. Uma busca vetorial única entrega o que achar e termina.

Três ressalvas:

- Sen et al. observam que o LongMemEval favorece trechos literais, como datas, números e nomes. Perguntas vagas ou com sinônimos podem inverter o resultado.
- Com **uma só** busca, o quadro muda: em Yuan et al. [18], a média foi de 57,1% só com palavras e 77,2% com busca híbrida reordenada **[C]**.
- Em muitos idiomas, flexões, acentos e escritas sem espaço entre palavras atrapalham a busca literal. Nenhum desses estudos mede isso.

**Leitura:** comece por palavras, com a IA no controle; some a busca vetorial quando os testes mostrarem perda por sinônimos. Uma ajuda barata é a própria IA sugerir sinônimos na consulta **[P]**.

### 5.4 Quanto entregar

Com orçamento de 512 tokens, reordenar os 50 melhores candidatos antes de escolher somou 22,6 pontos no LongMemEval e 11,0 no LoCoMo [19] **[C]**. Quanto menor o espaço, mais importa escolher bem. O RECOMP [28] comprime o que foi encontrado e pode devolver **vazio** quando nada serve, comportamento que vale copiar.

Também vale **retirar** o que já foi usado: limpar do contexto resultados antigos de ferramentas reduziu o consumo em 84% em um teste interno da Anthropic com buscas em 100 rodadas [39] **[A]**. Se a memória pode ser lida de novo pelo id, ela não precisa ficar ocupando espaço.

O caminho recomendado é a **revelação progressiva** **[P]**:

```mermaid
flowchart LR
  A["1. Busca<br/>título, data, 1 linha, id"] --> B{"Basta?"}
  B -- sim --> E[Responder]
  B -- não --> C["2. Ler o trecho<br/>pelo id"]
  C --> D{"Basta?"}
  D -- sim --> E
  D -- não --> F["3. Ler os vizinhos<br/>ou o original"]
  F --> E
```

### 5.5 Onde colocar: o cache

Os provedores cobram menos quando o **começo** do contexto se repete exatamente. Na Anthropic, ler do cache custa 0,1 vez o preço normal, ou 0,05 em alguns modelos recentes, e gravar por 5 minutos custa 1,25 vez [26]. A OpenAI anuncia descontos de até 95% e também exige que o prefixo inteiro coincida [27].

Em mais de 500 sessões com três provedores, o cache reduziu o custo entre 41 e 80%. Posicionar o conteúdo variável no fim do *system prompt* e deixar resultados de ferramentas fora do cache deu ganhos mais consistentes do que cachear tudo [25] **[C]**.

A conta mostra o tamanho do problema **[P]**. Prefixo de 20 mil tokens, 20 chamadas dentro da validade do cache, multiplicadores de 1,25 e 0,1:

| Situação | Cálculo | Equivale a |
|---|---|--:|
| Prefixo estável | 20.000 × 1,25 + 19 × 20.000 × 0,1 | **63.000 tokens** |
| Sem cache | 20 × 20.000 | 400.000 tokens |
| Memória muda no início a cada chamada | 20 × 20.000 × 1,25 | **500.000 tokens** |

Inserir memórias novas no topo sai quase **8 vezes** mais caro neste exemplo, que considera só o prefixo.

**Regras derivadas**

1. O cartão inicial é gerado uma vez por sessão e não muda durante ela.
2. Memórias encontradas entram no **fim**, como resultado de ferramenta.
3. Nada de hora atual ou contadores no cartão.
4. A mesma consulta sobre os mesmos dados devolve bytes idênticos, com ordem fixa.

### 5.6 Em que formato

Formatos compactos prometem economia, mas a evidência é mista:

| Estudo | Resultado |
|---|---|
| McMillan [29], 9.649 experimentos e 11 modelos | Sem diferença significativa de acerto entre YAML, Markdown, JSON e TOON. O modelo pesou muito mais. Formatos compactos podem até gastar mais quando são pouco familiares **[C]** |
| Kutschka e Geiger [30], tarefas de agente | TOON reduziu até 18% dos tokens, com perda de 9 pontos de acerto e falhas em cascata em várias rodadas **[C]** |
| Matveev [31], geração | JSON simples teve o melhor acerto final **[C]** |

**Leitura:** o formato rende pouco perto de *entregar menos coisa*. Sugerimos JSON para o protocolo, que o MCP já usa, e texto simples para o conteúdo lido pela IA **[P]**.

## 6. Dados não são memórias

"Gosto de café" é memória. Uma planilha com 3 mil gastos é dado. Tratar os dois igual é um erro caro.

Buscar por semelhança devolve *alguns* registros. Para "quantas viagens fiz no ano passado?" é preciso olhar **todos**. Em um teste com 100 casos, sistemas baseados em busca ficaram entre 6 e 43%; representações que a IA pode executar chegaram a 99 e 100% [32] **[A]**. No mesmo trabalho, estruturar os dados se pagou depois de 3 a 11 consultas.

| Pergunta | Caminho |
|---|---|
| "O que decidimos sobre o logotipo?" | Buscar memórias |
| "Quanto gastei em março?" | Calcular sobre os dados |
| "Por que gastei mais em março?" | Calcular, depois buscar o contexto |

Consulta estruturada também tem limite: métodos com SQL acertam muito em dados organizados e pioram em tabelas com texto livre, onde o híbrido se sai melhor [34] **[C]**. Nem toda pergunta real cabe em SQL ou em busca simples; no TAG-Bench, os métodos usuais resolveram no máximo 20% [33] **[C]**.

**Princípio:** o dado fica onde está; a IA recebe o **resultado**, não a tabela. Em um exemplo da Anthropic, filtrar em código faz a IA ver 5 linhas em vez de 10 mil; em outro, o uso caiu de 150 mil para 2 mil tokens [35] **[A]**.

Para o projeto, isso sugere dois depósitos lógicos **[P]**: **memórias**, com busca por conteúdo, e **coleções**, com campos tipados e operações de filtrar, contar, somar e agrupar.

## 7. A interface com as IAs

A ferramenta também ocupa contexto. Uma configuração típica com vários servidores consome cerca de 55 mil tokens só em definições, e a escolha correta piora acima de 30 a 50 ferramentas [37] **[A]**. Num experimento com lojas simuladas, agentes com RAG, MCP ou NLWeb usaram de 47 a 140 mil tokens por tarefa, contra 241 mil navegando em HTML [44] **[C]**: interface feita para IA compensa.

Recomendações de quem projeta ferramentas para agentes [36] **[T]**: poucas ferramentas, respostas limitadas por padrão, paginação e opção de resposta concisa. No exemplo citado, a versão concisa usou 72 tokens e a detalhada, 206.

**Conjunto mínimo sugerido** **[P]**

| Ferramenta | Faz | Devolve |
|---|---|---|
| `remember` | Acrescenta uma memória, podendo citar a que substitui | `id` |
| `search` | Busca com filtros de tipo, projeto e período | Lista curta: id, data, título, uma linha |
| `read` | Lê por id, com vizinhos opcionais | Texto original e origem |
| `query` | Filtra, conta e soma em coleções | Só o resultado |
| `forget` | Apaga de fato, com confirmação da pessoa | Confirmação |

As mesmas operações por HTTP atendem programas que não falam MCP. O cartão de início de sessão pode ser um recurso à parte, para não depender de a IA se lembrar de pedir.

## 8. Usar bem: quando a memória atrapalha

Encontrar a memória certa não garante usá-la direito.

- **Bajulação.** Memórias podem levar a IA a concordar demais com a pessoa e sacrificar a exatidão; há um benchmark só para isso [41] **[T]**.
- **Contexto errado.** Uma memória pode ser relevante e, mesmo assim, não admissível: de outra pessoa, de outro projeto ou já vencida. Restringir a busca ao espaço correto elevou a cobertura de 0,432 para 0,533 e cortou 98,3% dos cálculos de semelhança [42] **[C]**. É raro um filtro melhorar segurança, acerto e custo ao mesmo tempo.
- **Instrução escondida.** Um texto guardado pode conter ordens maliciosas, inclusive plantadas só por conversa [47]. Levantamento sobre o tema recomenda integrar origem e versões às defesas [45].
- **Modelo forte, memória fraca.** Um estudo pequeno, com uma só conversa, sugere que um leitor melhor não recupera o que um gravador pior deixou de fora [43] **[C]**.

**Regras de entrega** **[P]:** toda memória chega com data, origem e indicação de *dito*, *observado* ou *inferido*; vem marcada como dado, não como instrução; e a ausência de resultado é dita com clareza, em vez de preenchida com o "mais parecido".

## 9. Síntese para o Personal AI OS

Hipótese de projeto **[P]**.

```mermaid
flowchart TB
  subgraph Salvar
    S1[Sessão ou pedido] --> S2["Registro original<br/>0 chamadas de IA"]
    S2 --> S3[Índice de palavras]
    S2 -. segundo plano .-> S4[Resumos e ligações]
  end
  subgraph Usar
    U0["Cartão curto<br/>1 vez por sessão"] --> IA((IA))
    IA --> U1["search e read"]
    IA --> U2[query]
    U1 --> IA
    U2 --> IA
  end
  S3 --> U1
  S4 --> U0
  S4 --> U1
```

| Decisão | Escolha | Base | Confiança |
|---|---|---|---|
| Gravação | Original, sem IA no caminho | [3], [4], [18] | Alta |
| Organização | Em segundo plano, incremental | [6], [8], [10] | Média |
| Busca inicial | Palavras, controlada pela IA | [14], [15], [16], [17] | Média |
| Busca vetorial | Opcional, depois de medir | [12], [18] | Média |
| Entrega | Sob demanda e progressiva | [19], [22], [40] | Média |
| Posição | Início estável, novidades no fim | [25], [26], [27] | Alta |
| Dados | Coleções com cálculo | [32], [34], [35] | Média |
| Filtros | Projeto, pessoa e validade antes da busca | [42] | Média |

Duas consequências boas para as regras do projeto: quase tudo o que aparece como mais eficiente **não exige modelo de IA no servidor** e pode ser feito com a biblioteca padrão do Rust. E o formato já escolhido, texto com uma anotação por linha e só de acréscimo, é parecido com o usado pelo GrepMem [16].

Um conflito a resolver: o registro será cifrado em repouso. As IAs não poderão usar *grep* direto no arquivo; a busca terá de passar pelo programa, com ele desbloqueado.

### Hipóteses a testar

- **H5.** Busca por palavras controlada pela IA, com sinônimos sugeridos por ela, fica a até 5 pontos da busca híbrida, em vários idiomas.
- **H6.** Revelação progressiva reduz os tokens lidos pela metade sem perda relevante de acerto.
- **H7.** Um cartão de até 500 tokens reduz buscas repetidas no início das sessões.
- **H8.** `query` supera `search` em perguntas de contagem e soma.

Os limiares são metas nossas para decidir, não resultados da literatura.

## 10. Limitações

- Revisão narrativa, com seleção sujeita a viés; a maioria dos artigos foi lida pelo resumo.
- Muitos são *preprints*, e vários resultados vêm de quem criou o sistema ou vende o serviço.
- Os números vêm de modelos, métricas e dados diferentes e **não são comparáveis entre si**.
- Quase todos os testes são em inglês e sobre conversas.
- Preços e regras de cache mudam; os citados são os da data deste estudo.
- A conta da seção 5.5 é um exemplo simplificado, não uma medição.

## 11. Conclusão

**P1.** O sistema captura a sessão; a pessoa e a IA marcam o que importa. Grava-se o original na hora e organiza-se depois.
**P2.** A IA deve controlar a busca, começando por palavras, com filtros aplicados antes.
**P3.** Pouco, no fim do contexto e em camadas. O formato importa menos que a quantidade.
**P4.** Dados devem ser calculados. A IA recebe o resultado, não a tabela.

Em uma frase: **gravar barato, buscar sob demanda, entregar pouco e calcular em vez de ler.**

## Referências

1. Liu, N. F.; Lin, K.; Hewitt, J. et al. *Lost in the Middle: How Language Models Use Long Contexts*. arXiv:2307.03172, 2023. <https://arxiv.org/abs/2307.03172>
2. Chroma. *Context Rot*. Consultado em 1 jan. 2027. <https://www.trychroma.com/research/context-rot>
3. An, T. *Fidelity Before Structure: Verbatim Chunks Beat Lossy Artifact Extraction in Long-Conversation LLM Memory*. arXiv:2601.00821, 2025. <https://arxiv.org/abs/2601.00821>
4. Sharma, R.; Lall, R. *When Does Selection Replace Extraction? A Pre-Registered Test of Agent Memory with a Typed Decision Model*. arXiv:2609.34227, 2026. <https://arxiv.org/abs/2609.34227>
5. Yang, C.; Sun, Z.; Wei, W. et al. *Beyond Static Summarization: Proactive Memory Extraction for LLM Agents*. arXiv:2601.04463, 2026. <https://arxiv.org/abs/2601.04463>
6. Fang, J.; Deng, X.; Xu, H. et al. *LightMem: Lightweight and Efficient Memory-Augmented Generation*. arXiv:2510.18866, 2025. <https://arxiv.org/abs/2510.18866>
7. Yan, S.; Yang, X.; Huang, Z. et al. *Memory-R1: Enhancing Large Language Model Agents to Manage and Utilize Memories via Reinforcement Learning*. arXiv:2508.19828, 2025. <https://arxiv.org/abs/2508.19828>
8. Zhang, Q.; Hu, C.; Upasani, S. et al. *Agentic Context Engineering: Evolving Contexts for Self-Improving Language Models*. arXiv:2510.04618, 2025. <https://arxiv.org/abs/2510.04618>
9. Anand, M.; Raj, S.; Jha, A. V. et al. *MEMOIR: A Training-Free Memory Lifecycle for Long-Horizon LLM Agents*. arXiv:2611.07631, 2026. <https://arxiv.org/abs/2611.07631>
10. Zhou, W.; Zhou, X.; Han, S. et al. *Are We Ready For An Agent-Native Memory System?*. arXiv:2606.24775, 2026. <https://arxiv.org/abs/2606.24775>
11. Chen, T.; Wang, H.; Chen, S. et al. *Dense X Retrieval: What Retrieval Granularity Should We Use?*. arXiv:2312.06648, 2023. <https://arxiv.org/abs/2312.06648>
12. Anthropic. *Introducing Contextual Retrieval*. Consultado em 1 jan. 2027. <https://www.anthropic.com/engineering/contextual-retrieval>
13. Günther, M.; Mohr, I.; Williams, D. J. et al. *Late Chunking: Contextual Chunk Embeddings Using Long-Context Embedding Models*. arXiv:2409.04701, 2024. <https://arxiv.org/abs/2409.04701>
14. Sen, S.; Kasturi, A.; Lumer, E. et al. *Is Grep All You Need? How Agent Harnesses Reshape Agentic Search*. arXiv:2605.15184, 2026. <https://arxiv.org/abs/2605.15184>
15. Li, R.; Zhang, L.; Xu, B. et al. *When Your Agent Opens the Chat App: Agent-Controlled Search over Raw Chat Logs Rivals Structured Memory*. arXiv:2608.12888, 2026. <https://arxiv.org/abs/2608.12888>
16. Yang, Z.; Shi, T.; Zhao, J. *Forget Freely, Grep Later: Lossless, Index-Free Memory for Long-Horizon LLM Agents*. arXiv:2611.25123, 2026. <https://arxiv.org/abs/2611.25123>
17. Chen, Z.; Gu, J.; Yin, J. et al. *Exploring Cross-Scenario Generality of Agentic Memory Systems: Diagnostics and a Strong Baseline*. arXiv:2606.04315, 2026. <https://arxiv.org/abs/2606.04315>
18. Yuan, B.; Su, Y.; Yao, K. *Diagnosing Retrieval vs. Utilization Bottlenecks in LLM Agent Memory*. arXiv:2603.02473, 2026. <https://arxiv.org/abs/2603.02473>
19. Koneru, K.; Kumar, S.; Radhakrishnan, R. *What Matters Under a Token Budget? An Empirical Study of Conversational Memory Retrieval*. arXiv:2612.40094, 2026. <https://arxiv.org/abs/2612.40094>
20. Asai, A.; Wu, Z.; Wang, Y. et al. *Self-RAG: Learning to Retrieve, Generate, and Critique through Self-Reflection*. arXiv:2310.11511, 2023. <https://arxiv.org/abs/2310.11511>
21. Jeong, S.; Baek, J.; Cho, S. et al. *Adaptive-RAG: Learning to Adapt Retrieval-Augmented Large Language Models through Question Complexity*. arXiv:2403.14403, 2024. <https://arxiv.org/abs/2403.14403>
22. Wu, Y.; Zhang, L.; Zhou, Y. et al. *Remember When It Matters: Proactive Memory Agent for Long-Horizon Agents*. arXiv:2607.08716, 2026. <https://arxiv.org/abs/2607.08716>
23. Cai, Y.; Li, W.; Zhou, J. et al. *Ask Only When Needed: Proactive Retrieval from Memory and Skills for Experience-Driven Lifelong Agents*. arXiv:2604.20572, 2026. <https://arxiv.org/abs/2604.20572>
24. Bei, Y.; Liu, Z.; Wei, T. et al. *Prospective Memory for Proactive LLM Agents*. arXiv:2611.05731, 2026. <https://arxiv.org/abs/2611.05731>
25. Lumer, E.; Nizar, F.; Jangiti, A. et al. *Don't Break the Cache: An Evaluation of Prompt Caching for Long-Horizon Agentic Tasks*. arXiv:2601.06007, 2026. <https://arxiv.org/abs/2601.06007>
26. Anthropic. *Prompt caching*. Consultado em 1 jan. 2027. <https://platform.claude.com/docs/en/build-with-claude/prompt-caching>
27. OpenAI. *Prompt caching*. Consultado em 1 jan. 2027. <https://developers.openai.com/api/docs/guides/prompt-caching>
28. Xu, F.; Shi, W.; Choi, E. *RECOMP: Improving Retrieval-Augmented LMs with Compression and Selective Augmentation*. arXiv:2310.04408, 2023. <https://arxiv.org/abs/2310.04408>
29. McMillan, D. *Structured Context Engineering for File-Native Agentic Systems: Evaluating Schema Accuracy, Format Effectiveness, and Multi-File Navigation at Scale*. arXiv:2602.05447, 2026. <https://arxiv.org/abs/2602.05447>
30. Kutschka, L.; Geiger, B. *Notation Matters: A Benchmark Study of Token-Optimized Formats in Agentic AI Systems*. arXiv:2605.29676, 2026. <https://arxiv.org/abs/2605.29676>
31. Matveev, I. *Token-Oriented Object Notation vs JSON: A Benchmark of Plain and Constrained Decoding Generation*. arXiv:2603.03306, 2026. <https://arxiv.org/abs/2603.03306>
32. Li, B. *User as Code: Executable Memory for Personalized Agents*. arXiv:2606.16707, 2026. <https://arxiv.org/abs/2606.16707>
33. Biswal, A.; Patel, L.; Jha, S. et al. *Text2SQL is Not Enough: Unifying AI and Databases with TAG*. arXiv:2408.14717, 2024. <https://arxiv.org/abs/2408.14717>
34. Zhang, Y.; Maekawa, S.; Bhutani, N. *Same Content, Different Representations: A Controlled Study for Table QA*. arXiv:2509.22983, 2025. <https://arxiv.org/abs/2509.22983>
35. Anthropic. *Code execution with MCP*. Consultado em 1 jan. 2027. <https://www.anthropic.com/engineering/code-execution-with-mcp>
36. Anthropic. *Writing effective tools for agents*. Consultado em 1 jan. 2027. <https://www.anthropic.com/engineering/writing-tools-for-agents>
37. Anthropic. *Tool search tool*. Consultado em 1 jan. 2027. <https://platform.claude.com/docs/en/agents-and-tools/tool-use/tool-search-tool>
38. Anthropic. *Memory tool*. Consultado em 1 jan. 2027. <https://platform.claude.com/docs/en/agents-and-tools/tool-use/memory-tool>
39. Anthropic. *Managing context on the Claude Developer Platform*. Consultado em 1 jan. 2027. <https://claude.com/blog/context-management>
40. Anthropic. *Effective context engineering for AI agents*. Consultado em 1 jan. 2027. <https://www.anthropic.com/engineering/effective-context-engineering-for-ai-agents>
41. Xiang, Z.; Chen, Z.; Tang, Y. et al. *MemSyco-Bench: Benchmarking Sycophancy in Agent Memory*. arXiv:2607.01071, 2026. <https://arxiv.org/abs/2607.01071>
42. Wang, Z.; Wang, X.; Addai, E. et al. *The Right Memory in the Wrong Context: Verifying Retrieval Admissibility in Long-Term Agent Memory*. arXiv:2610.07309, 2026. <https://arxiv.org/abs/2610.07309>
43. Peng, Z. *MemoryTax: The Bitter Lesson of Agent Memory*. arXiv:2610.29823, 2026. <https://arxiv.org/abs/2610.29823>
44. Steiner, A.; Peeters, R.; Bizer, C. *MCP vs RAG vs NLWeb vs HTML: A Comparison of the Effectiveness and Efficiency of Different Agent Interfaces to the Web (Technical Report)*. arXiv:2511.23281, 2025. <https://arxiv.org/abs/2511.23281>
45. Lin, Z.; Hao, X.; Fu, R. et al. *A Survey on Long-Term Memory Security in LLM Agents: Attacks, Defenses, and Governance Across the Memory Lifecycle*. arXiv:2604.16548, 2026. <https://arxiv.org/abs/2604.16548>
46. Ye, C.; Liu, Y.; Wang, Y. et al. *Auto-Dreamer: Learning Offline Memory Consolidation for Language Agents*. arXiv:2605.20616, 2026. <https://arxiv.org/abs/2605.20616>
47. Dong, S.; Xu, S.; He, P. et al. *Memory Injection Attacks on LLM Agents via Query-Only Interaction*. arXiv:2503.03704, 2025. <https://arxiv.org/abs/2503.03704>
