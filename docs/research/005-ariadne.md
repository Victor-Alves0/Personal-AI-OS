# Ariadne: busca e reordenação de memórias

**Estudo 005** · 1 de janeiro de 2027 · Revisão narrativa da literatura · Aprofunda a busca tratada nos estudos [001](001-mnemosine.md) e [002](002-hypomnemata.md)

> Ariadne deu a Teseu o fio que permitia encontrar o caminho dentro do labirinto.

## Resumo

**Contexto.** Guardar bem não basta: a memória só é útil se a certa aparecer na hora certa, no pouco espaço que a IA tem para ler.
**Objetivo.** Comparar formas de buscar, reordenar (*rerank*) e filtrar memórias, com atenção ao português e a um sistema local sem dependências.
**Método.** Revisão narrativa de artigos, bancos de prova e documentação até 1 de janeiro de 2027.
**Resultados.** (1) Reordenar rende muito quando cabe pouco texto e quase nada quando cabe bastante. (2) Em português, a busca por palavras com redução de flexões (*stemming*) ainda supera modelos pequenos na busca, mas perde na reordenação. (3) Um modelo de 300 milhões de parâmetros chega perto de outros 25 vezes maiores em português. (4) Um bônus pequeno de recência é seguro; um grande prejudica. (5) Reordenar pode **piorar** a capacidade de dizer "não sei".
**Conclusão.** Propomos começar por palavras, filtros e a própria IA como reordenadora, medir com perguntas reais e só então somar modelos locais.

**Palavras-chave:** reordenação, *rerank*, BM25, *embeddings*, busca híbrida, recência, abstenção, português.

## Sumário

1. [Introdução](#1-introdução)
2. [Método](#2-método)
3. [As etapas de uma busca](#3-as-etapas-de-uma-busca)
4. [Primeira etapa: encontrar candidatos](#4-primeira-etapa-encontrar-candidatos)
5. [Busca em português](#5-busca-em-português)
6. [Segunda etapa: reordenar](#6-segunda-etapa-reordenar)
7. [Recência, importância e uso](#7-recência-importância-e-uso)
8. [Montar o resultado](#8-montar-o-resultado)
9. [Saber que não há resposta](#9-saber-que-não-há-resposta)
10. [Como medir](#10-como-medir)
11. [Síntese para o Personal AI OS](#11-síntese-para-o-personal-ai-os)
12. [Limitações](#12-limitações)
13. [Conclusão](#13-conclusão)
14. [Referências](#referências)

## 1. Introdução

**Perguntas de pesquisa**

- **P1.** Quando vale a pena reordenar, e com quê?
- **P2.** O que funciona em português?
- **P3.** Como usar o tempo e a importância sem esconder o que é certo?
- **P4.** O que cabe em Rust sem dependências?

## 2. Método

Revisão **narrativa**, não sistemática. Os artigos do arXiv tiveram título, autoria e resumo conferidos. Em [1], [2], [3], [4], [5], [6], [7], [8], [9] e [10] foram consultados também trechos do texto completo. Nenhum modelo foi executado por nós.

Marcação: **[C]** comparação controlada ou benchmark de várias abordagens; **[A]** resultado dos autores do próprio sistema; **[T]** teoria ou documentação; **[P]** proposta nossa, sem teste.

## 3. As etapas de uma busca

```mermaid
flowchart LR
  Q[Pergunta] --> F["Filtrar<br/>projeto, validade, permissão"]
  F --> B["Encontrar<br/>dezenas de candidatos"]
  B --> R["Reordenar<br/>poucos melhores"]
  R --> D["Decidir<br/>há resposta?"]
  D -- sim --> M["Montar<br/>sem repetição, no orçamento"]
  D -- não --> N["Dizer que não achou"]
```

A primeira etapa precisa ser **rápida** e não perder a memória certa. A segunda pode ser **lenta e cuidadosa**, porque vê poucas. Nenhuma reordenação recupera o que a primeira não trouxe.

**Filtrar vem antes.** Uma memória parecida pode ser de outra pessoa, de outro projeto ou já não valer. Em um estudo, limitar a busca ao espaço correto elevou de 43,2% para 53,3% a presença da evidência entre os 20 primeiros, com 98,3% menos comparações [11] **[C]**. É uma regra simples, sem modelo nenhum.

## 4. Primeira etapa: encontrar candidatos

| Técnica | Ideia | Bom em | Fraco em |
|---|---|---|---|
| **BM25** | Palavras em comum, pesando as raras | Nomes, códigos, datas | Sinônimos |
| **Vetor denso** (*embedding*) | Um vetor por texto; compara significados | Paráfrases | Termos raros e exatos |
| **Esparsa aprendida**, como SPLADE [12] | Um modelo escolhe e pesa palavras, até ausentes | Unir os dois anteriores | Exige modelo |
| **Interação tardia**, como ColBERT [13] | Um vetor por palavra, comparados no fim | Detalhe com custo moderado | Índice maior |
| **Grafo** | Segue ligações entre notas | Perguntas com vários passos | Depende de boas ligações |

**Combinar.** A fusão por posição, RRF, soma 1/(60 + posição) em cada lista e evita calibrar notas de escalas diferentes [14]. Em holandês, unir BM25 e um modelo denso venceu o melhor deles sozinho em quatro de cinco conjuntos; **acrescentar vetores estáticos**, versões muito leves, só piorou [15] **[C]**. Mais uma busca nem sempre é melhor.

**Só usar o caro quando for preciso.** O AgentIR olha a distância entre a primeira e a segunda nota do BM25. Se for grande, para ali. No LongMemEval, pulou a busca densa em 63% das perguntas sem perda detectável de acerto; no LoCoMo, em todas, porque o BM25 sozinho era o melhor [6] **[A]**.

**Melhorar a pergunta.** O HyDE pede a um modelo que invente uma resposta provável e busca textos parecidos com ela [16]. Aqui, a IA que pergunta já é um modelo: pode mandar duas ou três formulações, com sinônimos, na mesma chamada **[P]**.

## 5. Busca em português

Até 2026, a evidência era quase toda traduzida ou em inglês. O **MTEB-BR** mudou isso, com tarefas criadas em português brasileiro [7] **[C]**:

- a posição de um modelo no ranking multilíngue prevê só em parte a posição em português; um modelo em 3º lugar lá ficou em 49º aqui;
- o **EmbeddingGemma**, com 300 milhões de parâmetros, obteve 0,649, contra 0,670 do **Qwen3-Embedding-8B**, 25 vezes maior, com intervalos de confiança que se sobrepõem;
- ser feito para português **não bastou**: pesou mais ter sido treinado para busca.

Os autores do banco reconhecem erros de execução em três modelos na versão do artigo, nenhum deles citado aqui.

**Palavras contra modelos pequenos.** Comparação publicada com o DoZero [8], na escala de 0 a 100 **[A]**:

| Método | Parâmetros | Busca | Reordenação |
|---|--:|--:|--:|
| **BM25 com *stemmer* português** | nenhum | **53,8** | 35,0 |
| multilingual-e5-small | 118 M | 50,7 | 48,0 |
| DoZero, três tamanhos, um vetor por palavra | 1,5 a 37,5 M | 50,2 a 53,1 | 45,0 a 47,8 |

Três leituras:

1. **BM25 é uma base forte em português**, desde que reduza as flexões: "reunião" e "reuniões" devem coincidir. O RSLP [17] é um algoritmo clássico de regras, que cabe em Rust puro.
2. Os modelos pequenos brilham na **segunda** etapa. Isso sugere BM25 primeiro e modelo depois.
3. Um modelo de 1,5 milhão de parâmetros processa 390 trechos por segundo em quatro núcleos de CPU. Essa escala torna realista executar um modelo em Rust próprio.

Há evidência direta do ganho: no Quati, conjunto de páginas brasileiras, reordenar os mil primeiros do BM25 elevou o nDCG@10 de 0,333 para 0,633; em documentos jurídicos longos, com cem candidatos, só de 0,356 para 0,403 [18] **[C]**. O Quati tem 50 perguntas, portanto a margem de erro é larga.

Nenhum desses bancos mede **notas pessoais**.

## 6. Segunda etapa: reordenar

### 6.1 Tipos

| Tipo | Como funciona | Custo | Observação |
|---|---|---|---|
| **Regras** | Soma recência, projeto, título | Quase zero | Não entende significado |
| **Interação tardia** | Compara vetores palavra a palavra | Baixo | Textos podem ser preparados antes |
| ***Cross-encoder*** [19] | Lê pergunta e nota **juntas**, uma nota por vez | Médio | A forma clássica |
| **LLM por lista** [20] | Recebe todas e devolve a ordem | Alto | Melhor em perguntas que exigem raciocínio |
| **Modelo de decisão** [2] | Diz se cada nota serve, com nota estável | Médio | Serve também para descartar |

### 6.2 Quanto ajuda

O fator que mais decide é **quanto texto cabe na resposta**:

| Condição | Ganho no LoCoMo | Ganho no LongMemEval |
|---|--:|--:|
| 512 tokens, 50 candidatos [4] **[C]** | +11,0 | +22,6 |
| 3 de 30 candidatos [5] **[C]** | +17,4 | +9,1 |
| Orçamento generoso [5] **[C]** | +1,5 | +1,1 |

Outros achados:

- **Não precisa treinar.** Ajustar o reordenador com exemplos de memória não superou o modelo pronto em acerto [4] **[C]**.
- **Pequeno basta muitas vezes.** Em pesquisa profunda na web, um *cross-encoder* de 0,6 bilhão chegou a 52,9% de acerto, contra 56,0% do reordenador por lista com modelo maior, a um custo bem menor [3] **[C]**.
- **Mais candidatos podem atrapalhar.** Reordenar cada vez mais documentos ajuda no começo e depois **piora** [9] **[C]**. Algumas dezenas são um bom começo **[P]**.
- **LLM é caro.** Em tarefas variadas, o custo chegou a 1.431 vezes o de um modelo de *embedding* de qualidade semelhante; a vantagem do LLM está em buscas que exigem raciocínio [21] **[C]**.

### 6.3 A IA que pergunta já é uma reordenadora

O Claude ou o Codex que consulta a memória lê os resultados e escolhe. Se o programa devolver 10 a 15 resultados de **uma linha**, com identificador, a própria IA faz a reordenação por lista e pede o texto só das melhores **[P]**. É a revelação progressiva do [estudo 002](002-hypomnemata.md#54-quanto-entregar).

| | IA escolhe entre linhas | Reordenador local |
|---|---|---|
| Dependência | Nenhuma | Modelo e execução de rede neural |
| Custo | Tokens e uma ida e volta a mais | Processamento local |
| Bom para | Conversa com agente | Memória inserida **automaticamente**, sem a IA pedir |
| Risco | Linha mal escrita esconde a nota | Nota errada com muita confiança |

Por isso o título e a primeira linha de cada memória importam tanto.

## 7. Recência, importância e uso

Os *Generative Agents* popularizaram a soma de três notas: **relevância**, **recência** (queda de 0,5% por hora do jogo desde o último acesso) e **importância** (de 1 a 10, dada pelo modelo) [10] **[T]**. A receita foi feita para personagens simulados.

O que se mediu depois:

- **Bônus pequeno é estável.** Em perguntas do LongMemEval ligadas ao tempo, a evidência apareceu entre os dez primeiros em cerca de 97% dos casos para uma faixa larga de valores. Com peso seis vezes maior que o escolhido, caiu a 74% nas perguntas sobre informação atualizada [6] **[A]**.
- **Utilidade vai além da semelhança.** O GATE pesa validade no tempo, valor para a pessoa e risco de atrapalhar; somou 11 pontos no LoCoMo e 2,6 no LongMemEval **[A]**, mas depende de estimativas de um modelo [22].

**Cuidado com três confusões [P]:**

| Sinal | Uso correto | Erro comum |
|---|---|---|
| **Validade** | Filtro: o endereço antigo não vale mais | Tratar como recência: o aniversário é antigo e continua certo |
| **Recência** | Desempate pequeno | Enterrar fatos permanentes |
| **Frequência de uso** | Desempate pequeno, com limite | Círculo vicioso: o que aparece é usado, e por isso aparece mais |

**Importância** dita pela pessoa, como fixar uma nota, vale mais que nota dada por modelo.

## 8. Montar o resultado

- **Evitar repetição.** Cinco versões do mesmo fato desperdiçam espaço. O MMR [23] escolhe cada item pelo que é relevante e **diferente** dos já escolhidos.
- **Completar o conjunto.** Perguntas que cruzam conversas precisam de **todas** as evidências. O AgentMemRec trata isso como montar um conjunto, não uma lista, e relata de 10 a 31 pontos de ganho sobre outros métodos em perguntas de várias sessões, sem chamar um LLM para escolher [24] **[A]**.
- **Preencher o orçamento.** Com 2.048 tokens, 50 candidatos deixavam espaço vazio; ampliar para 100 levou o acerto de 60% para 66% [4] **[C]**. O número de candidatos deve acompanhar o orçamento.
- **Mostrar a data e a origem**, para a IA julgar.

## 9. Saber que não há resposta

Uma busca comum sempre devolve alguma coisa, mesmo sem resposta. Isso convida a inventar.

- **Reordenar piora a abstenção.** Com três trechos, a IA reconheceu corretamente que não havia resposta em 63,6% das perguntas sem reordenação e em 48,8% a 54,1% com ela. Um contexto que *parece* relevante encoraja a responder [5] **[C]**.
- **Dizer "não achei" funciona, conforme a IA.** Uma frase de recusa da ferramenta elevou a abstenção de 23% para 97% em modelos Qwen3. Em modelos Claude mais fortes, quase não mudou, pois responderam de memória; ali funcionou melhor a instrução do sistema [25] **[C]**.
- **O difícil é detectar.** As notas de alguns reordenadores se acumulam perto de zero, o que impede um corte confiável [1] **[A]**. Modelos de decisão buscam notas estáveis para isso [2] **[A]**.

Proposta **[P]**: devolver sempre um campo de **confiança** em três níveis (forte, fraca, nenhuma), calculado por sinais simples, como quantos termos raros da pergunta aparecem na nota. Em "nenhuma", devolver só a frase "não há memória sobre isso", sem itens parecidos.

## 10. Como medir

Nenhum número deste estudo prevê o desempenho nas **suas** notas. É preciso um teste próprio:

1. Reunir de 50 a 100 perguntas reais, em português, com a nota correta de cada uma.
2. Incluir de 15 a 20% de perguntas **sem resposta**.
3. Incluir sinônimos, flexões, datas, nomes e informação que mudou.
4. Separar uma parte que nunca é usada para ajustar.

| Medida | O que responde |
|---|---|
| **Recall@30** | A nota certa chegou à segunda etapa? |
| **MRR** | Em que altura ela aparece? |
| **nDCG@10** | A ordem geral está boa? |
| **Abstenção correta** | Reconheceu que não havia? |
| **Tokens por acerto** | Quanto custou cada resposta certa? |
| **Tempo p95** | Quão lenta é nos piores casos? |

Se o **Recall@30** for baixo, o problema é a primeira etapa, e reordenar não resolve. Se for alto e o **MRR** baixo, vale investir em reordenação.

## 11. Síntese para o Personal AI OS

Hipótese de projeto **[P]**, em fases. Cada uma só começa se a medição mostrar necessidade.

| Fase | O que entra | Exige modelo? | Base | Confiança |
|---|---|:-:|---|---|
| **1** | Filtros, BM25 com redução de flexões e acentos, bônus pequeno de recência, confiança | Não | [11], [8], [6] | Alta |
| **2** | IA como reordenadora: linhas curtas, várias formulações | Não | [20] | Média |
| **3** | Sem repetição, orçamento de tokens, vizinhos no grafo | Não | [24], [4] | Média |
| **4** | Modelo pequeno local para reordenar | Sim | [8], [18] | Média |
| **5** | Busca por significado, unida por RRF | Sim | [7], [15] | Média |

**As três primeiras cabem em Rust sem dependências.** As outras pedem um arquivo de pesos externo e um executor de rede neural escrito por nós. Por isso a ordem põe a reordenação com modelo minúsculo antes da busca por significado.

### Se houver vetores

- **Não é preciso índice especial.** 50 mil notas com vetores de 768 números em precisão simples ocupam 154 MB. Cortados para 256 números de um byte, 13 MB. Comparar todos é viável em um computador comum. O corte só serve a modelos treinados para isso, pela técnica Matryoshka [26], como o EmbeddingGemma [27].
- **Vetor é dado sensível.** Um estudo recuperou 92% de textos curtos de 32 tokens exatamente a partir de seus vetores [28] **[C]**. Eles devem ficar cifrados como as notas, e os índices só existir em memória com o cofre aberto.
- **Trocar de modelo obriga a recalcular tudo.** O registro original, não o índice, é a fonte da verdade.

### Licenças

Situação em 1 de janeiro de 2027, no Hugging Face: Qwen3-Embedding e Qwen3-Reranker de 0,6 B e BGE-reranker-v2-m3 usam Apache-2.0; BGE-M3, MIT; o EmbeddingGemma tem termos próprios do Google; o Jina-reranker-v3 proíbe uso comercial. Por ser um repositório público, convém preferir Apache ou MIT.

### Hipóteses a testar

- **H15.** A redução de flexões melhora o Recall@30 em português em pelo menos 5 pontos sobre BM25 simples.
- **H16.** A IA escolhendo entre 15 linhas fica a até 3 pontos de um reordenador local dedicado.
- **H17.** O campo de confiança eleva a abstenção correta em pelo menos 15 pontos sem reduzir o acerto em mais de 2.
- **H18.** As fases 1 a 3 respondem em menos de 20 ms com 50 mil notas, sem contar a IA.

Os limiares são metas nossas, não resultados da literatura.

## 12. Limitações

- Revisão narrativa, sujeita a viés de seleção; vários artigos foram lidos só pelo resumo.
- Muitos são *preprints*, e parte dos resultados vem dos autores dos sistemas.
- LoCoMo e LongMemEval medem conversas, em inglês. MTEB-BR e DoZero têm o mesmo autor, e nenhum banco cobre notas pessoais em português.
- Os ganhos de estudos diferentes não são comparáveis entre si: mudam modelo, orçamento e juiz.
- A combinação proposta nunca foi testada como um todo.

## 13. Conclusão

**P1.** Reordenar vale quando cabe pouco texto. Para conversar com agentes, a própria IA pode fazê-lo; para memória automática, um modelo pequeno.
**P2.** BM25 com redução de flexões é o melhor começo. Um modelo pequeno ajuda mais na segunda etapa que na primeira.
**P3.** Validade é filtro; recência e uso são apenas desempate.
**P4.** Filtros, BM25, fusão, recência, diversidade e confiança cabem. Modelos ficam para quando a medição pedir.

Em uma frase: **filtrar antes, buscar por palavras, deixar a IA escolher, admitir quando não achou e medir antes de complicar.**

## Referências

1. Li, C.; Zhang, M.; Kang, J. et al. *MemReranker: Reasoning-Aware Reranking for Agent Memory Retrieval*. arXiv:2605.06132, 2026. <https://arxiv.org/abs/2605.06132>
2. Xue, S.; Zhang, Z.; Hu, N. *Instinct-Reranker: From Ranking to Decisions in Retrieval*. arXiv:2612.00868, 2026. <https://arxiv.org/abs/2612.00868>
3. Sharifymoghaddam, S.; Lin, J. *Rerank Before You Reason: Analyzing Reranking Tradeoffs through Effective Token Cost in Deep Search Agents*. arXiv:2601.14224, 2026. <https://arxiv.org/abs/2601.14224>
4. Koneru, K.; Kumar, S.; Radhakrishnan, R. *What Matters Under a Token Budget? An Empirical Study of Conversational Memory Retrieval*. arXiv:2612.40094, 2026. <https://arxiv.org/abs/2612.40094>
5. Sharma, R.; Lall, R. *When Does Selection Replace Extraction? A Pre-Registered Test of Agent Memory with a Typed Decision Model*. arXiv:2609.34227, 2026. <https://arxiv.org/abs/2609.34227>
6. Yuan, A.; Zhang, H.; Nazarian, S. *AgentIR: A Workload-Adaptive Cascade Retrieval Substrate for Long-Term Conversational Memory*. arXiv:2605.25092, 2026. <https://arxiv.org/abs/2605.25092>
7. Stekel, T. R. C. *MTEB-BR: A Text Embedding Benchmark for Brazilian Portuguese*. arXiv:2607.04581, 2026. <https://arxiv.org/abs/2607.04581>
8. Stekel, T. R. C. *DoZero: Tiny Portuguese Embedding Models Trained from Scratch*. arXiv:2612.13444, 2026. <https://arxiv.org/abs/2612.13444>
9. Jacob, M.; Lindgren, E.; Zaharia, M. et al. *Drowning in Documents: Consequences of Scaling Reranker Inference*. arXiv:2411.11767, 2024. <https://arxiv.org/abs/2411.11767>
10. Park, J. S.; O'Brien, J. C.; Cai, C. J. et al. *Generative Agents: Interactive Simulacra of Human Behavior*. arXiv:2304.03442, 2023. <https://arxiv.org/abs/2304.03442>
11. Wang, Z.; Wang, X.; Addai, E. et al. *The Right Memory in the Wrong Context: Verifying Retrieval Admissibility in Long-Term Agent Memory*. arXiv:2610.07309, 2026. <https://arxiv.org/abs/2610.07309>
12. Formal, T.; Piwowarski, B.; Clinchant, S. *SPLADE: Sparse Lexical and Expansion Model for First Stage Ranking*. arXiv:2107.05720, 2021. <https://arxiv.org/abs/2107.05720>
13. Khattab, O.; Zaharia, M. *ColBERT: Efficient and Effective Passage Search via Contextualized Late Interaction over BERT*. arXiv:2004.12832, 2020. <https://arxiv.org/abs/2004.12832>
14. Cormack, G. V.; Clarke, C. L. A.; Buettcher, S. *Reciprocal rank fusion outperforms condorcet and individual rank learning methods*. SIGIR, 2009. <https://doi.org/10.1145/1571941.1572114>
15. Barata, A. P. *Do Static Embeddings Add Value to Hybrid Dutch Retrieval?*. arXiv:2608.02112, 2026. <https://arxiv.org/abs/2608.02112>
16. Gao, L.; Ma, X.; Lin, J. et al. *Precise Zero-Shot Dense Retrieval without Relevance Labels*. arXiv:2212.10496, 2022. <https://arxiv.org/abs/2212.10496>
17. Orengo, V. M.; Huyck, C. *A stemming algorithm for the Portuguese language*. SPIRE, 2001. <https://doi.org/10.1109/SPIRE.2001.989755>
18. Fernandes, L. C.; Pereira, J. *Jev-as-a-Judge for Brazilian Portuguese Information Retrieval: Relevance Assessment and Reranking*. arXiv:2610.23346, 2026. <https://arxiv.org/abs/2610.23346>
19. Nogueira, R.; Cho, K. *Passage Re-ranking with BERT*. arXiv:1901.04085, 2019. <https://arxiv.org/abs/1901.04085>
20. Sun, W.; Yan, L.; Ma, X. et al. *Is ChatGPT Good at Search? Investigating Large Language Models as Re-Ranking Agents*. arXiv:2304.09542, 2023. <https://arxiv.org/abs/2304.09542>
21. Assadi, A. E.; Muennighoff, N.; Lee, J. *The Embedder's Dilemma: LLMs Are Better, but at What Cost?*. arXiv:2608.12875, 2026. <https://arxiv.org/abs/2608.12875>
22. Dedert, A.; Kirstein, F.; Ruas, T. et al. *Which Memories Should a Dialogue Agent Use? Utility-Based Access to Long-Term Memory*. arXiv:2612.43628, 2026. <https://arxiv.org/abs/2612.43628>
23. Carbonell, J.; Goldstein, J. *The use of MMR, diversity-based reranking for reordering documents and producing summaries*. SIGIR, 1998. <https://doi.org/10.1145/290941.291025>
24. Zhang, X.; Sun, W. *Agent Memory as Recommendation: Recommender-System Design for Long-Term Memory of LLM Agents*. arXiv:2610.34673, 2026. <https://arxiv.org/abs/2610.34673>
25. Chandradevan, R.; Ghosh, S.; Selvendran, V. *Search Engines Never Say No: How Frozen Agents React When the Retrieval Tool Refuses*. arXiv:2610.05348, 2026. <https://arxiv.org/abs/2610.05348>
26. Kusupati, A.; Bhatt, G.; Rege, A. et al. *Matryoshka Representation Learning*. arXiv:2205.13147, 2022. <https://arxiv.org/abs/2205.13147>
27. Vera, H. S.; Dua, S.; Zhang, B. et al. *EmbeddingGemma: Powerful and Lightweight Text Representations*. arXiv:2509.20354, 2025. <https://arxiv.org/abs/2509.20354>
28. Morris, J. X.; Kuleshov, V.; Shmatikov, V. et al. *Text Embeddings Reveal (Almost) As Much As Text*. arXiv:2310.06816, 2023. <https://arxiv.org/abs/2310.06816>
