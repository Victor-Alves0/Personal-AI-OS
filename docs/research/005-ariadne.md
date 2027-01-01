# Ariadne: busca e reordenação de memórias

**Estudo 005** · 1 de janeiro de 2027 · Revisão narrativa da literatura · Aprofunda a busca tratada nos estudos [001](001-mnemosine.md) e [002](002-hypomnemata.md)

> Ariadne deu a Teseu o fio que permitia encontrar o caminho dentro do labirinto.

## Resumo

**Contexto.** Guardar bem não basta: a memória só é útil se a certa aparecer na hora certa, no pouco espaço que a IA tem para ler.
**Objetivo.** Comparar formas de buscar, reordenar (*rerank*) e filtrar memórias, em muitos idiomas e em um sistema local sem dependências.
**Método.** Revisão narrativa de artigos, bancos de prova e documentação até 1 de janeiro de 2027.
**Resultados.** (1) Reordenar rende muito quando cabe pouco texto e quase nada quando cabe bastante. (2) Unir busca por palavras e por significado venceu cada uma isolada em 15 de 16 idiomas comparados. (3) Modelos pequenos, de 300 a 560 milhões de parâmetros, já têm bom desempenho multilíngue. (4) Um bônus pequeno de recência é seguro; um grande prejudica. (5) Reordenar pode **piorar** a capacidade de dizer "não sei".
**Conclusão.** Propomos começar por palavras, filtros e a própria IA como reordenadora, medir com perguntas reais e só então somar modelos locais.

**Palavras-chave:** reordenação, *rerank*, BM25, *embeddings*, busca híbrida, recência, abstenção, multilíngue.

## Sumário

1. [Introdução](#1-introdução)
2. [Método](#2-método)
3. [As etapas de uma busca](#3-as-etapas-de-uma-busca)
4. [Primeira etapa: encontrar candidatos](#4-primeira-etapa-encontrar-candidatos)
5. [Busca em muitos idiomas](#5-busca-em-muitos-idiomas)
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
- **P2.** O que funciona em qualquer idioma?
- **P3.** Como usar o tempo e a importância sem esconder o que é certo?
- **P4.** O que cabe em Rust sem dependências?

## 2. Método

Revisão **narrativa**, não sistemática. Os artigos do arXiv tiveram título, autoria e resumo conferidos. Em [1], [2], [3], [4], [5], [6], [7], [8] e [9] foram consultados também trechos do texto completo. Nenhum modelo foi executado por nós.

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

**Filtrar vem antes.** Uma memória parecida pode ser de outra pessoa, de outro projeto ou já não valer. Em um estudo, limitar a busca ao espaço correto elevou de 43,2% para 53,3% a presença da evidência entre os 20 primeiros, com 98,3% menos comparações [10] **[C]**. É uma regra simples, sem modelo nenhum.

## 4. Primeira etapa: encontrar candidatos

| Técnica | Ideia | Bom em | Fraco em |
|---|---|---|---|
| **BM25** | Palavras em comum, pesando as raras | Nomes, códigos, datas | Sinônimos |
| **Vetor denso** (*embedding*) | Um vetor por texto; compara significados | Paráfrases | Termos raros e exatos |
| **Esparsa aprendida**, como SPLADE [11] | Um modelo escolhe e pesa palavras, até ausentes | Unir os dois anteriores | Exige modelo |
| **Interação tardia**, como ColBERT [12] | Um vetor por palavra, comparados no fim | Detalhe com custo moderado | Índice maior |
| **Grafo** | Segue ligações entre notas | Perguntas com vários passos | Depende de boas ligações |

**Combinar.** A fusão por posição, RRF, soma 1/(60 + posição) em cada lista e evita calibrar notas de escalas diferentes [13]. Em holandês, unir BM25 e um modelo denso venceu o melhor deles sozinho em quatro de cinco conjuntos; **acrescentar vetores estáticos**, versões muito leves, só piorou [14] **[C]**. Mais uma busca nem sempre é melhor.

**Só usar o caro quando for preciso.** O AgentIR olha a distância entre a primeira e a segunda nota do BM25. Se for grande, para ali. No LongMemEval, pulou a busca densa em 63% das perguntas sem perda detectável de acerto; no LoCoMo, em todas, porque o BM25 sozinho era o melhor [6] **[A]**.

**Melhorar a pergunta.** O HyDE pede a um modelo que invente uma resposta provável e busca textos parecidos com ela [15]. Aqui, a IA que pergunta já é um modelo: pode mandar duas ou três formulações, com sinônimos, na mesma chamada **[P]**.

## 5. Busca em muitos idiomas

O projeto é aberto e deve servir a pessoas de qualquer idioma, inclusive a quem mistura vários nas próprias notas. Nenhuma escolha pode depender de uma língua só.

### 5.1 O que a evidência mostra

O MIRACL compara buscas na Wikipedia com julgamentos feitos por falantes nativos [7] **[C]**. Médias dos 16 idiomas com resultados de referência:

| Método | nDCG@10 | Recall@100 |
|---|--:|--:|
| Palavras (BM25, com análise própria de cada idioma) | 0,393 | 0,787 |
| Significado (mDPR, modelo de 2021) | 0,415 | 0,788 |
| **As duas juntas** | **0,578** | **0,889** |

- A união venceu cada método isolado no nDCG@10 em **15 dos 16** idiomas.
- Nenhum dos dois serve sozinho a todos: palavras venceram com folga em finlandês, tailandês e télugo; significado, em chinês, francês e espanhol.

Sobre os modelos:

- No MMTEB, com mais de 500 tarefas e 250 idiomas, o melhor modelo público foi um de **560 milhões** de parâmetros, à frente de outros com bilhões [16] **[C]**.
- O EmbeddingGemma, de 300 milhões, relata o melhor resultado entre modelos com menos de 500 milhões, inclusive depois de compactado [17] **[A]**.
- A família Qwen3, a partir de 0,6 bilhão, cobre busca e reordenação multilíngues [18] **[A]**.

**Média multilíngue não garante cada idioma.** O teste próprio (seção 10) deve usar os idiomas de quem usa o sistema.

### 5.2 Palavras sem depender do idioma

| Técnica | Vantagem | Limite |
|---|---|---|
| Separar palavras pelas regras do Unicode [19] | Uma regra para muitas escritas | Chinês, japonês, tailandês e laosiano exigem dicionário ou outro mecanismo |
| Ignorar maiúsculas e, como alternativa, acentos | Simples | Em alguns idiomas o acento distingue palavras |
| **Sequências de caracteres** (*n-grams*) | Dispensa regras de cada língua; foi estudada em vários idiomas europeus [20] | Índice maior |
| Reduzir flexões (*stemming*) | Une formas da mesma palavra | Exige regras **por idioma** |

Proposta **[P]**: índice por palavras **e** por sequências de caracteres, igual para todos os idiomas. Redução de flexões, só como complemento opcional, nunca como requisito. A IA que consulta também pode mandar a pergunta em mais de um idioma na mesma chamada.

## 6. Segunda etapa: reordenar

### 6.1 Tipos

| Tipo | Como funciona | Custo | Observação |
|---|---|---|---|
| **Regras** | Soma recência, projeto, título | Quase zero | Não entende significado |
| **Interação tardia** | Compara vetores palavra a palavra | Baixo | Textos podem ser preparados antes |
| ***Cross-encoder*** [21] | Lê pergunta e nota **juntas**, uma nota por vez | Médio | A forma clássica |
| **LLM por lista** [22] | Recebe todas e devolve a ordem | Alto | Melhor em perguntas que exigem raciocínio |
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
- **Mais candidatos podem atrapalhar.** Reordenar cada vez mais documentos ajuda no começo e depois **piora** [8] **[C]**. Algumas dezenas são um bom começo **[P]**.
- **LLM é caro.** Em tarefas variadas, o custo chegou a 1.431 vezes o de um modelo de *embedding* de qualidade semelhante; a vantagem do LLM está em buscas que exigem raciocínio [23] **[C]**.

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

Os *Generative Agents* popularizaram a soma de três notas: **relevância**, **recência** (queda de 0,5% por hora do jogo desde o último acesso) e **importância** (de 1 a 10, dada pelo modelo) [9] **[T]**. A receita foi feita para personagens simulados.

O que se mediu depois:

- **Bônus pequeno é estável.** Em perguntas do LongMemEval ligadas ao tempo, a evidência apareceu entre os dez primeiros em cerca de 97% dos casos para uma faixa larga de valores. Com peso seis vezes maior que o escolhido, caiu a 74% nas perguntas sobre informação atualizada [6] **[A]**.
- **Utilidade vai além da semelhança.** O GATE pesa validade no tempo, valor para a pessoa e risco de atrapalhar; somou 11 pontos no LoCoMo e 2,6 no LongMemEval **[A]**, mas depende de estimativas de um modelo [24].

**Cuidado com três confusões [P]:**

| Sinal | Uso correto | Erro comum |
|---|---|---|
| **Validade** | Filtro: o endereço antigo não vale mais | Tratar como recência: o aniversário é antigo e continua certo |
| **Recência** | Desempate pequeno | Enterrar fatos permanentes |
| **Frequência de uso** | Desempate pequeno, com limite | Círculo vicioso: o que aparece é usado, e por isso aparece mais |

**Importância** dita pela pessoa, como fixar uma nota, vale mais que nota dada por modelo.

## 8. Montar o resultado

- **Evitar repetição.** Cinco versões do mesmo fato desperdiçam espaço. O MMR [25] escolhe cada item pelo que é relevante e **diferente** dos já escolhidos.
- **Completar o conjunto.** Perguntas que cruzam conversas precisam de **todas** as evidências. O AgentMemRec trata isso como montar um conjunto, não uma lista, e relata de 10 a 31 pontos de ganho sobre outros métodos em perguntas de várias sessões, sem chamar um LLM para escolher [26] **[A]**.
- **Preencher o orçamento.** Com 2.048 tokens, 50 candidatos deixavam espaço vazio; ampliar para 100 levou o acerto de 60% para 66% [4] **[C]**. O número de candidatos deve acompanhar o orçamento.
- **Mostrar a data e a origem**, para a IA julgar.

## 9. Saber que não há resposta

Uma busca comum sempre devolve alguma coisa, mesmo sem resposta. Isso convida a inventar.

- **Reordenar piora a abstenção.** Com três trechos, a IA reconheceu corretamente que não havia resposta em 63,6% das perguntas sem reordenação e em 48,8% a 54,1% com ela. Um contexto que *parece* relevante encoraja a responder [5] **[C]**.
- **Dizer "não achei" funciona, conforme a IA.** Uma frase de recusa da ferramenta elevou a abstenção de 23% para 97% em modelos Qwen3. Em modelos Claude mais fortes, quase não mudou, pois responderam de memória; ali funcionou melhor a instrução do sistema [27] **[C]**.
- **O difícil é detectar.** As notas de alguns reordenadores se acumulam perto de zero, o que impede um corte confiável [1] **[A]**. Modelos de decisão buscam notas estáveis para isso [2] **[A]**.

Proposta **[P]**: devolver sempre um campo de **confiança** em três níveis (forte, fraca, nenhuma), calculado por sinais simples, como quantos termos raros da pergunta aparecem na nota. Em "nenhuma", devolver só a frase "não há memória sobre isso", sem itens parecidos.

## 10. Como medir

Nenhum número deste estudo prevê o desempenho nas **suas** notas. É preciso um teste próprio:

1. Reunir de 50 a 100 perguntas reais, nos idiomas de quem usa, com a nota correta de cada uma.
2. Incluir de 15 a 20% de perguntas **sem resposta**.
3. Incluir sinônimos, flexões, mistura de idiomas, datas, nomes e informação que mudou.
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
| **1** | Filtros, BM25 por palavras e sequências de caracteres, bônus pequeno de recência, confiança | Não | [10], [7], [6] | Alta |
| **2** | IA como reordenadora: linhas curtas, várias formulações | Não | [22] | Média |
| **3** | Sem repetição, orçamento de tokens, vizinhos no grafo | Não | [26], [4] | Média |
| **4** | Busca por significado com modelo multilíngue, unida por RRF | Sim | [7], [16], [14] | Alta |
| **5** | Modelo pequeno local para reordenar | Sim | [4], [3] | Média |

**As três primeiras cabem em Rust sem dependências.** As outras pedem um arquivo de pesos externo e um executor de rede neural escrito por nós. A busca por significado vem antes da reordenação local porque foi a união das buscas que mais ajudou entre idiomas, e a IA já pode fazer o papel de reordenadora. Para escritas em que separar palavras é difícil, a fase 4 pode ser necessária desde cedo.

### Se houver vetores

- **Não é preciso índice especial.** 50 mil notas com vetores de 768 números em precisão simples ocupam 154 MB. Cortados para 256 números de um byte, 13 MB. Comparar todos é viável em um computador comum. O corte só serve a modelos treinados para isso, pela técnica Matryoshka [28], como o EmbeddingGemma [17].
- **Vetor é dado sensível.** Um estudo recuperou 92% de textos curtos de 32 tokens exatamente a partir de seus vetores [29] **[C]**. Eles devem ficar cifrados como as notas, e os índices só existir em memória com o cofre aberto.
- **Trocar de modelo obriga a recalcular tudo.** O registro original, não o índice, é a fonte da verdade.

### Licenças

Situação em 1 de janeiro de 2027, no Hugging Face: Qwen3-Embedding e Qwen3-Reranker de 0,6 B e BGE-reranker-v2-m3 usam Apache-2.0; BGE-M3, MIT; o EmbeddingGemma tem termos próprios do Google; o Jina-reranker-v3 proíbe uso comercial. Por ser um repositório público, convém preferir Apache ou MIT.

### Hipóteses a testar

- **H15.** Somar sequências de caracteres às palavras melhora o Recall@30 em pelo menos 5 pontos na média de 10 idiomas de escritas diferentes, sem piorar nenhum em mais de 2.
- **H16.** A IA escolhendo entre 15 linhas fica a até 3 pontos de um reordenador local dedicado.
- **H17.** O campo de confiança eleva a abstenção correta em pelo menos 15 pontos sem reduzir o acerto em mais de 2.
- **H18.** As fases 1 a 3 respondem em menos de 20 ms com 50 mil notas, sem contar a IA.

Os limiares são metas nossas, não resultados da literatura.

## 12. Limitações

- Revisão narrativa, sujeita a viés de seleção; vários artigos foram lidos só pelo resumo.
- Muitos são *preprints*, e parte dos resultados vem dos autores dos sistemas.
- LoCoMo e LongMemEval medem conversas, em inglês. O MIRACL mede Wikipedia, e o modelo denso usado nele é antigo. Nenhum banco cobre notas pessoais em muitos idiomas.
- Os ganhos de estudos diferentes não são comparáveis entre si: mudam modelo, orçamento e juiz.
- A combinação proposta nunca foi testada como um todo.

## 13. Conclusão

**P1.** Reordenar vale quando cabe pouco texto. Para conversar com agentes, a própria IA pode fazê-lo; para memória automática, um modelo pequeno.
**P2.** Unir palavras e significado, com técnicas que não dependam de um idioma. Enquanto não houver modelo, palavras e sequências de caracteres.
**P3.** Validade é filtro; recência e uso são apenas desempate.
**P4.** Filtros, BM25, fusão, recência, diversidade e confiança cabem. Modelos ficam para quando a medição pedir.

Em uma frase: **filtrar antes, começar por palavras, deixar a IA escolher, admitir quando não achou e medir antes de complicar.**

## Referências

1. Li, C.; Zhang, M.; Kang, J. et al. *MemReranker: Reasoning-Aware Reranking for Agent Memory Retrieval*. arXiv:2605.06132, 2026. <https://arxiv.org/abs/2605.06132>
2. Xue, S.; Zhang, Z.; Hu, N. *Instinct-Reranker: From Ranking to Decisions in Retrieval*. arXiv:2612.00868, 2026. <https://arxiv.org/abs/2612.00868>
3. Sharifymoghaddam, S.; Lin, J. *Rerank Before You Reason: Analyzing Reranking Tradeoffs through Effective Token Cost in Deep Search Agents*. arXiv:2601.14224, 2026. <https://arxiv.org/abs/2601.14224>
4. Koneru, K.; Kumar, S.; Radhakrishnan, R. *What Matters Under a Token Budget? An Empirical Study of Conversational Memory Retrieval*. arXiv:2612.40094, 2026. <https://arxiv.org/abs/2612.40094>
5. Sharma, R.; Lall, R. *When Does Selection Replace Extraction? A Pre-Registered Test of Agent Memory with a Typed Decision Model*. arXiv:2609.34227, 2026. <https://arxiv.org/abs/2609.34227>
6. Yuan, A.; Zhang, H.; Nazarian, S. *AgentIR: A Workload-Adaptive Cascade Retrieval Substrate for Long-Term Conversational Memory*. arXiv:2605.25092, 2026. <https://arxiv.org/abs/2605.25092>
7. Zhang, X.; Thakur, N.; Ogundepo, O. et al. *Making a MIRACL: Multilingual Information Retrieval Across a Continuum of Languages*. arXiv:2210.09984, 2022. <https://arxiv.org/abs/2210.09984>
8. Jacob, M.; Lindgren, E.; Zaharia, M. et al. *Drowning in Documents: Consequences of Scaling Reranker Inference*. arXiv:2411.11767, 2024. <https://arxiv.org/abs/2411.11767>
9. Park, J. S.; O'Brien, J. C.; Cai, C. J. et al. *Generative Agents: Interactive Simulacra of Human Behavior*. arXiv:2304.03442, 2023. <https://arxiv.org/abs/2304.03442>
10. Wang, Z.; Wang, X.; Addai, E. et al. *The Right Memory in the Wrong Context: Verifying Retrieval Admissibility in Long-Term Agent Memory*. arXiv:2610.07309, 2026. <https://arxiv.org/abs/2610.07309>
11. Formal, T.; Piwowarski, B.; Clinchant, S. *SPLADE: Sparse Lexical and Expansion Model for First Stage Ranking*. arXiv:2107.05720, 2021. <https://arxiv.org/abs/2107.05720>
12. Khattab, O.; Zaharia, M. *ColBERT: Efficient and Effective Passage Search via Contextualized Late Interaction over BERT*. arXiv:2004.12832, 2020. <https://arxiv.org/abs/2004.12832>
13. Cormack, G. V.; Clarke, C. L. A.; Buettcher, S. *Reciprocal rank fusion outperforms condorcet and individual rank learning methods*. SIGIR, 2009. <https://doi.org/10.1145/1571941.1572114>
14. Barata, A. P. *Do Static Embeddings Add Value to Hybrid Dutch Retrieval?*. arXiv:2608.02112, 2026. <https://arxiv.org/abs/2608.02112>
15. Gao, L.; Ma, X.; Lin, J. et al. *Precise Zero-Shot Dense Retrieval without Relevance Labels*. arXiv:2212.10496, 2022. <https://arxiv.org/abs/2212.10496>
16. Enevoldsen, K.; Chung, I.; Kerboua, I. et al. *MMTEB: Massive Multilingual Text Embedding Benchmark*. arXiv:2502.13595, 2025. <https://arxiv.org/abs/2502.13595>
17. Vera, H. S.; Dua, S.; Zhang, B. et al. *EmbeddingGemma: Powerful and Lightweight Text Representations*. arXiv:2509.20354, 2025. <https://arxiv.org/abs/2509.20354>
18. Zhang, Y.; Li, M.; Long, D. et al. *Qwen3 Embedding: Advancing Text Embedding and Reranking Through Foundation Models*. arXiv:2506.05176, 2025. <https://arxiv.org/abs/2506.05176>
19. Unicode Consortium. *Unicode Text Segmentation*. UAX #29. <https://www.unicode.org/reports/tr29/>
20. McNamee, P.; Mayfield, J. *Character N-Gram Tokenization for European Language Text Retrieval*. Information Retrieval, 2004. <https://doi.org/10.1023/B:INRT.0000009441.78971.be>
21. Nogueira, R.; Cho, K. *Passage Re-ranking with BERT*. arXiv:1901.04085, 2019. <https://arxiv.org/abs/1901.04085>
22. Sun, W.; Yan, L.; Ma, X. et al. *Is ChatGPT Good at Search? Investigating Large Language Models as Re-Ranking Agents*. arXiv:2304.09542, 2023. <https://arxiv.org/abs/2304.09542>
23. Assadi, A. E.; Muennighoff, N.; Lee, J. *The Embedder's Dilemma: LLMs Are Better, but at What Cost?*. arXiv:2608.12875, 2026. <https://arxiv.org/abs/2608.12875>
24. Dedert, A.; Kirstein, F.; Ruas, T. et al. *Which Memories Should a Dialogue Agent Use? Utility-Based Access to Long-Term Memory*. arXiv:2612.43628, 2026. <https://arxiv.org/abs/2612.43628>
25. Carbonell, J.; Goldstein, J. *The use of MMR, diversity-based reranking for reordering documents and producing summaries*. SIGIR, 1998. <https://doi.org/10.1145/290941.291025>
26. Zhang, X.; Sun, W. *Agent Memory as Recommendation: Recommender-System Design for Long-Term Memory of LLM Agents*. arXiv:2610.34673, 2026. <https://arxiv.org/abs/2610.34673>
27. Chandradevan, R.; Ghosh, S.; Selvendran, V. *Search Engines Never Say No: How Frozen Agents React When the Retrieval Tool Refuses*. arXiv:2610.05348, 2026. <https://arxiv.org/abs/2610.05348>
28. Kusupati, A.; Bhatt, G.; Rege, A. et al. *Matryoshka Representation Learning*. arXiv:2205.13147, 2022. <https://arxiv.org/abs/2205.13147>
29. Morris, J. X.; Kuleshov, V.; Shmatikov, V. et al. *Text Embeddings Reveal (Almost) As Much As Text*. arXiv:2310.06816, 2023. <https://arxiv.org/abs/2310.06816>
