# Mnemósine: tipos de memória e como representá-las e organizá-las em um second brain compartilhado entre IAs

**Estudo 001** · 1 de janeiro de 2027 · Revisão narrativa da literatura

> Mnemósine é, na mitologia grega, a personificação da memória e a mãe das musas.

## Resumo

**Contexto.** Sistemas de memória para IAs misturam, sob o mesmo nome, o que é guardado (um fato, um acontecimento), a estrutura usada (grafo, vetor) e a dimensão do tempo.
**Objetivo.** Identificar os tipos de memória úteis a um second brain, como representar e organizar cada um, e o que a evidência sustenta.
**Método.** Revisão narrativa de ciência cognitiva, recuperação de informação, bancos de dados temporais e memória de agentes, com literatura até dezembro de 2026.
**Resultados.** (1) Grafo é uma *representação* e tempo é uma *dimensão*; nenhum dos dois é um tipo de memória. (2) Nenhuma representação vence em todas as tarefas: grafos ajudam em perguntas que ligam vários fatos e perdem em consultas simples. (3) Nos estudos controlados encontrados, guardar o texto original iguala ou supera guardar só fatos extraídos, embora com contexto farto a extração possa vencer. (4) Similaridade semântica não distingue um fato vigente de um superado; isso exige validade temporal explícita.
**Conclusão.** Propomos, como hipótese a testar, um registro original imutável como fonte da verdade, com índices textual, vetorial, de grafo e temporal derivados dele e reconstruíveis.

**Palavras-chave:** memória de agentes, second brain, grafo de conhecimento, memória temporal, recuperação híbrida.

## Sumário

1. [Introdução](#1-introdução)
2. [Método](#2-método)
3. [Três perguntas que costumam ser confundidas](#3-três-perguntas-que-costumam-ser-confundidas)
4. [Tipos de memória](#4-tipos-de-memória)
5. [Como representar](#5-como-representar)
6. [Como organizar](#6-como-organizar)
7. [O que a evidência mostra](#7-o-que-a-evidência-mostra)
8. [Ciclo de vida e segurança](#8-ciclo-de-vida-e-segurança)
9. [Proposta para o Personal AI OS](#9-proposta-para-o-personal-ai-os)
10. [Limitações](#10-limitações)
11. [Conclusão](#11-conclusão)
12. [Referências](#referências)

## 1. Introdução

A ideia de estender a mente para fora do cérebro é anterior às IAs. Clark e Chalmers [1] argumentam que um caderno usado de forma confiável pode fazer parte do sistema cognitivo de uma pessoa. A literatura de *cognitive offloading* estuda o ato de transferir esforço mental para o ambiente [2]. Sparrow e colaboradores [3] relataram que, quando esperam ter acesso futuro a uma informação, as pessoas se lembram menos dela e mais de onde encontrá-la.

Um second brain para várias IAs tem uma exigência a mais: o leitor não é só a pessoa, mas também modelos diferentes, com janelas de contexto limitadas. Modelos também usam pior a informação que aparece no meio de um contexto longo [4]. Guardar tudo não basta; é preciso entregar pouco e certo.

**Perguntas de pesquisa**

- **P1.** Quais tipos de memória um second brain precisa distinguir?
- **P2.** Que estruturas de dados representam cada tipo?
- **P3.** Como organizar as memórias para pessoas e IAs?
- **P4.** O que a evidência empírica sustenta sobre essas escolhas?

## 2. Método

Esta é uma revisão **narrativa**, não sistemática: não houve protocolo registrado, dupla triagem nem busca exaustiva.

- **Fontes:** buscas na web, arXiv, Crossref e documentação oficial de ferramentas.
- **Inclusão:** modelos clássicos de memória humana; levantamentos sobre memória de agentes; estudos que comparam representações; sistemas com proposta estrutural distinta.
- **Verificação:** título, autoria e data dos trabalhos do arXiv foram conferidos na página de cada artigo; os demais, no Crossref.
- **Profundidade:** os trabalhos do arXiv foram lidos pelo resumo. Em cinco deles ([5], [6], [7], [8] e [65]) também consultamos trechos do texto completo. Os clássicos de ciência cognitiva são citados por suas teses conhecidas, sem nova leitura integral.

**Marcação da evidência**

| Marca | Significado |
|---|---|
| **[C]** | Comparação controlada ou benchmark de várias abordagens |
| **[A]** | Resultado relatado pelos autores do próprio sistema |
| **[T]** | Teoria, levantamento ou documentação |
| **[P]** | Proposta ou julgamento deste estudo, ainda sem teste |

## 3. Três perguntas que costumam ser confundidas

"Memória em grafo" e "memória temporal" aparecem com frequência ao lado de "memória episódica", como se fossem do mesmo gênero. Não são. Separamos três eixos **[P]**:

| Eixo | Pergunta | Exemplos |
|---|---|---|
| **Tipo** | *O que* é lembrado? | episódio, fato, procedimento, intenção |
| **Representação** | *Em que estrutura* fica? | texto, registro, vetor, grafo, árvore |
| **Dimensão** | *Que contexto* acompanha toda memória? | tempo, origem, confiança, acesso |

```mermaid
flowchart LR
  T["Tipo<br/>o que é lembrado"] --> M(("Memória"))
  R["Representação<br/>em que estrutura"] --> M
  D["Dimensão<br/>tempo, origem, confiança"] --> M
```

A consequência prática: o mesmo fato pode existir como frase, como vetor e como aresta de um grafo, sem deixar de ser um só fato. A escolha deixa de ser "grafo *ou* vetor" e passa a ser "quais vistas deste registro valem o custo".

Levantamentos recentes fazem separações próximas. Hu et al. [6] distinguem formas, funções e dinâmicas; Du [9] usa escopo temporal, substrato de representação e política de controle **[T]**.

## 4. Tipos de memória

### 4.1 Base cognitiva

O modelo de Atkinson e Shiffrin [10] separa memória sensorial, de curto prazo e de longo prazo. Baddeley e Hitch [11] substituem o curto prazo passivo por uma memória de **trabalho** ativa, de capacidade restrita: Cowan [12] estima cerca de quatro blocos. No longo prazo, Tulving [13] distingue a memória **episódica** (acontecimentos vividos) da **semântica** (conhecimento geral), e Squire [14] organiza os sistemas em declarativos e não declarativos, estes incluindo habilidades. A arquitetura CoALA [15] levou essa linguagem aos agentes de IA.

A analogia é útil como vocabulário, não como prova: funcionar no cérebro não garante que funcione em software.

### 4.2 Taxonomia para um second brain

| Tipo | O que guarda | Exemplo | Representação natural |
|---|---|---|---|
| **Trabalho** | O que importa para a tarefa atual | "Estou corrigindo o login" | Área pequena e temporária |
| **Episódica** | O que aconteceu, quando e com quem | "Em 3/3, decidimos usar SQLite" | Registro cronológico |
| **Semântica** | Fatos e conceitos | "O projeto X usa SQLite" | Documento, tripla |
| **Procedural** | Como fazer | "Passos para publicar uma versão" | Passos, script, regras |
| **Autobiográfica** | Quem é a pessoa: preferências, metas, relações | "Prefere respostas curtas" | Campos com histórico |
| **Prospectiva** | O que fazer no futuro | "Ao abrir o projeto, revisar a licença" | Gatilho e ação |
| **Reflexiva** | Conclusões e crenças derivadas | "Costuma abandonar projetos grandes" | Afirmação ligada às evidências |

**Trabalho.** Não é arquivo, é mesa. O MemGPT [16] trata a janela de contexto como memória principal e o restante como disco, movendo dados entre as camadas.

**Episódica.** É a matéria-prima dos demais tipos. Os *Generative Agents* [17] mantêm um registro completo das experiências em linguagem natural e dele derivam reflexões.

**Semântica.** É o episódio sem a cena. Na teoria dos sistemas complementares de aprendizagem [18], um sistema rápido registra episódios e outro, lento, extrai regularidades. É a inspiração direta da consolidação fora do horário de uso [19].

**Procedural.** O Voyager [20] guarda habilidades como código executável. O *Agent Workflow Memory* [21] extrai rotinas e relata ganhos relativos de sucesso de 24,6% e 51,1% em dois benchmarks **[A]**. Um estudo sobre *skills* observa que elas funcionam sobretudo como âncora da execução, não como fonte de fatos, e que achar a certa fica difícil: de 5 para 100 opções, a precisão de uso cai de 29,6% para 3,3% **[C]** [22].

**Autobiográfica.** Merece tipo próprio porque muda com o tempo e exige controle da pessoa. Há levantamento específico sobre grafos de memória personalizada [23].

**Prospectiva.** Lembrar de *fazer*. Einstein e McDaniel [24] diferenciam intenções disparadas por um evento e por um horário. Ela não aparece na taxonomia de agentes que consultamos em [5]. Como second brains vivem de intenções, consideramos o tipo essencial **[P]**.

**Reflexiva.** Precisa ficar separada dos fatos. O Hindsight [25] distingue fatos do mundo, experiências, resumos de entidades e crenças, justamente para não confundir evidência com inferência **[T]**.

> **E as memórias associativa, sentimental e espacial?** O levantamento [5] lista *associativa* e *sentimento* como tipos. Aqui, associação é tratada como ligação entre memórias (seção 5.5) e sentimento, como atributo de um episódio. A organização espacial é discutida na seção 6.4 **[P]**.

### 4.3 Dimensões presentes em toda memória

**Tempo.** Há mais de um. Bancos de dados bitemporais [26] separam:

- **tempo de validade**: quando o fato era verdade no mundo;
- **tempo de transação**: quando o sistema ficou sabendo.

Exemplo: em 10/3 a pessoa conta que mudou de cidade em 1/2. A validade começa em 1/2; o registro, em 10/3. Só com os dois se responde tanto "onde morava em fevereiro?" quanto "o que eu sabia em 5/3?". Para relações entre períodos (antes, durante, sobreposto), a referência é a álgebra de intervalos de Allen [27].

**Origem.** Quem disse, por qual meio, com base em quê. Na psicologia, o *source monitoring* [28] estuda como atribuímos origem às lembranças, e como erramos. Com várias IAs gravando, a origem é requisito de segurança (seção 8).

**Confiança, sensibilidade e uso.** O grau de certeza, quem pode ler e quando foi útil pela última vez.

## 5. Como representar

Hu et al. [6] classificam a memória textual em três formas: **plana** (sem ligações), **planar** (uma camada com estrutura, como grafo, árvore ou tabela) e **hierárquica** (várias camadas interligadas) **[T]**. As estruturas abaixo detalham essas formas.

### 5.1 Registro cronológico imutável

Sequência em que só se acrescenta.

```text
#1042 | 2027-03-10T14:02 | autor=ia:codex | "Mudei para Recife em fevereiro"
```

- **Boa para:** episódios, auditoria, desfazer erros, reconstruir todo o resto.
- **Limite:** sozinha, não responde perguntas por assunto.

### 5.2 Documento de texto

Notas em Markdown, com propriedades no início. No Obsidian, são pares `nome: valor` em YAML, com tipos como texto, lista, número e data, sem aninhamento [29].

- **Boa para:** conhecimento que a pessoa quer ler e editar; sobrevive ao programa que o criou.
- **Busca:** índice invertido com BM25 [30], eficiente para nomes, códigos e termos exatos.
- **Limite:** não encontra sinônimos.

### 5.3 Campo com valor (chave e valor)

`pessoa.cidade = Recife`

- **Boa para:** preferências e fatos com um só valor vigente. Atualização simples e barata.
- **Limite:** só funciona se cada revisão cair no campo certo. Deng e Sinchaisri [31] mostram que essa é a parte difícil: fusões perdidas mantêm valores velhos, e fusões erradas apagam os atuais **[C]**.

### 5.4 Vetor

O texto vira uma lista de números, e significados próximos ficam próximos. Para grandes volumes, índices como o HNSW [32] aceleram a busca; para coleções pequenas, comparar com todos pode bastar **[P]**.

- **Boa para:** perguntas feitas com palavras diferentes das usadas na nota.
- **Limites:** exige um modelo; erra em nomes e códigos; não entende vigência. Em um conjunto calibrado, o cosseno separou fato contradito de fato duplicado com AUROC de 0,59, perto do acaso **[A]** [33].

### 5.5 Grafo

Nós ligados por arestas. Há variações importantes:

| Variação | Nó | Aresta | Exemplo |
|---|---|---|---|
| **Grafo de notas** | nota | link sem tipo | Obsidian |
| **Grafo de conhecimento** | entidade | relação com nome | `Ana —trabalha_em→ Acme` |
| **Grafo temporal** | entidade | relação com período | `... [2024-01, 2026-06)` |
| **Hipergrafo** | entidade | liga vários nós de uma vez | reunião: Ana, Bia, projeto, data |

**O caso do Obsidian.** Os círculos são notas e as linhas são links internos. Quanto mais notas apontam para um nó, maior ele fica, e o grafo local permite escolher a profundidade [34]. *Backlinks* mostram quem aponta para a nota, incluindo menções ainda não ligadas [35]. A limitação para uma IA é que a linha diz *que* duas notas se relacionam, mas não *como*.

**Como se busca.** Partindo dos nós encontrados, a relevância se espalha pelos vizinhos. A ideia lembra a ativação por propagação de Collins e Loftus [36]. O HippoRAG [37] usa *Personalized PageRank* para isso.

**Hipergrafos.** Dividir um acontecimento com quatro participantes em pares perde o fato de que foi *um* acontecimento. Hiperarestas preservam a unidade [5][38]. Uma alternativa simples é criar um nó para o próprio evento **[P]**.

- **Boa para:** relações, perguntas em vários passos, navegação visual.
- **Limites:** extração cara e sujeita a erro, nomes duplicados, manutenção contínua.

### 5.6 Árvore ou hierarquia

Resumos de resumos, do geral ao detalhe. O RAPTOR [39] agrupa e resume trechos recursivamente; o GraphRAG [40] resume comunidades de entidades.

- **Boa para:** "quais são os temas principais?".
- **Limite:** resumos perdem detalhes e envelhecem quando a base muda.

### 5.7 Estrutura bitemporal

Não substitui as outras: acrescenta períodos a fatos ou arestas. O fato superado é **encerrado**, nunca apagado. O Zep [41] e o Engram [42] aplicam esse modelo a agentes.

```text
fato              válido_de    válido_até   registrado_em
mora_em: Natal    2023-05-01   2027-02-01   2026-08-15
mora_em: Recife   2027-02-01   —            2027-03-10
```

Esta tabela está simplificada: para reconstruir o que o sistema sabia em uma data passada, também é preciso guardar quando cada versão do registro deixou de valer.

### 5.8 Comparação

Julgamento deste estudo, a partir das fontes acima **[P]**. ● adequada, ◐ parcial, ○ inadequada.

| Representação | Trabalho | Episódica | Semântica | Procedural | Autobiográfica | Prospectiva | Reflexiva |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| Registro cronológico | ◐ | ● | ○ | ○ | ◐ | ○ | ○ |
| Documento de texto | ● | ◐ | ● | ● | ◐ | ◐ | ● |
| Chave e valor | ● | ○ | ◐ | ○ | ● | ◐ | ○ |
| Vetor | ○ | ◐ | ● | ◐ | ◐ | ○ | ◐ |
| Grafo | ◐ | ◐ | ● | ◐ | ● | ◐ | ● |
| Árvore | ○ | ◐ | ● | ◐ | ○ | ○ | ◐ |
| Bitemporal | ○ | ● | ● | ○ | ● | ● | ◐ |

Nenhuma linha cobre tudo. É o argumento central a favor de várias vistas sobre um único registro.

## 6. Como organizar

Representar é escolher a estrutura; organizar é decidir onde cada coisa fica e como se chega até ela.

### 6.1 Por ação: PARA

Tiago Forte propõe quatro grupos [43]: **Projetos** (esforços curtos com meta), **Áreas** (responsabilidades contínuas), **Recursos** (temas de interesse) e **Arquivo** (o que ficou inativo). O fluxo associado é o CODE: capturar, organizar, destilar e expressar [44]. É simples para pessoas, mas uma nota costuma pertencer a mais de um grupo.

### 6.2 Por ligação: Zettelkasten

Notas pequenas, uma ideia em cada, ligadas entre si. O A-MEM [45] aplica o princípio a agentes: cada memória nova recebe atributos e ligações, e pode atualizar as antigas **[A]**.

### 6.3 Por síntese: wiki mantido pela IA

Karpathy [46] descreve três camadas: fontes brutas intocadas, um wiki em Markdown escrito pela IA e um arquivo de regras. Um índice lista as páginas, e revisões periódicas procuram contradições e notas órfãs. Segundo ele, o índice basta em escala moderada, por volta de 100 fontes; acima disso, é preciso busca. O SoMem [47] segue caminho semelhante, com documentos ligados às evidências, e relata ganhos de 2,00 a 3,10 pontos sobre a melhor base comparada **[A]**.

### 6.4 Por lugar: palácio da memória

O método de loci associa lembranças a lugares. Em software, uma análise independente do MemPalace [48] atribui o desempenho principalmente ao texto original somado ao modelo vetorial, e não à metáfora espacial: alas e salas funcionam como filtros comuns **[C]**. Lugares podem ajudar a *pessoa* a navegar; não há aqui evidência de que melhorem a busca da IA.

### 6.5 Síntese

| Organização | Ajuda a pessoa | Ajuda a IA | Risco |
|---|---|---|---|
| PARA | decidir onde guardar | filtrar por contexto | nota com dois lugares |
| Zettelkasten | descobrir relações | expandir a busca | links sem critério |
| Wiki | ler a versão consolidada | consumir menos contexto | resumo errado vira verdade |
| Palácio | navegar visualmente | filtrar | confundir aparência com ganho |

Não encontramos estudo controlado que demonstre que Zettelkasten, PARA ou a visualização em grafo aumentem a produtividade de quem os usa. Como nossa busca não foi exaustiva, isso é ausência de evidência encontrada, não prova de ineficácia.

## 7. O que a evidência mostra

> Os números abaixo vêm de estudos com modelos, dados e métricas diferentes. **Não devem ser comparados entre tabelas.**

### 7.1 Texto original ou fatos extraídos?

| Estudo | Resultado | |
|---|---|---|
| Yuan et al. [7], LoCoMo | Trechos originais com busca híbrida: 81,1%, iguais ou acima de fatos extraídos e resumos. O método de busca variou a média em 20 pontos; a forma de escrita, em 3 a 8 | **[C]** |
| An [49], LongMemEval-S | Originais 67,4% e artefatos extraídos 45,4%. Originais se abstêm pior | **[C]** |
| Sharma e Lall [50] | Com pouco contexto, originais bem selecionados não são inferiores. **Com contexto farto, a extração foi mais precisa** | **[C]** |
| He et al. [51] | Em muitos casos, sistemas dedicados ficam abaixo do RAG simples | **[C]** |

**Leitura:** estruturar *além* do original é defensável; estruturar *no lugar* dele é arriscado. Há ainda uma perda sutil: consolidações transformam "estou trabalhando na empresa" em "trabalha na empresa", apagando o sinal de que era provisório [52] **[C]**.

### 7.2 Quando o grafo ajuda?

Resultados do GraphRAG-Bench [8], conjunto *Novel*, acurácia com GPT-4o-mini **[C]**:

| Tarefa | RAG com reordenação | MS-GraphRAG | HippoRAG 2 |
|---|--:|--:|--:|
| Encontrar um fato | **60,92** | 49,29 | 60,14 |
| Raciocínio complexo | 42,93 | 50,93 | **53,38** |
| Resumo contextual | 51,30 | **64,40** | 64,10 |
| *Tokens médios por pergunta* | *879* | *331.375*¹ | *1.008* |

¹ Modo global; o modo local usa 38.707. O custo do RAG é o do *V-RAG* da fonte, que não especifica ali se há reordenação.

**Leitura:** o grafo ajuda a ligar e resumir, não a achar um fato isolado. E o tipo de grafo muda tudo: o HippoRAG 2 obteve ganhos semelhantes com uma fração do contexto. Outra comparação também encontrou forças distintas em RAG e GraphRAG, com ganho ao combiná-los [53] **[C]**. No Mem0, a variante com grafo ficou cerca de 2% acima da versão sem ele [54] **[A]**.

### 7.3 O tempo precisa ser explícito?

| Estudo | Resultado | |
|---|---|---|
| MemStrata [33] | Obrigado a responder, o RAG deu valores superados em 15 a 40% das vezes; com validade bitemporal, cerca de 0% | **[A]** |
| Engram [42] | 83,6% contra 73,2% do histórico completo no LongMemEval_S, com cerca de 8 vezes menos tokens. Só com fatos, a cobertura caiu | **[A]** |
| Deng e Sinchaisri [31] | Sem resolver atualizações, 70,3% dos contextos expunham um valor superado | **[C]** |

**Leitura:** é o achado mais consistente desta revisão quanto à direção do efeito, embora dois dos três resultados venham dos autores dos sistemas.

### 7.4 Como buscar?

- **Combinar buscas.** BM25 é uma base robusta entre domínios [55]. A fusão por posição (RRF) [56] junta listas de buscas diferentes sem precisar calibrar suas notas.
- **Reordenar quando há pouco espaço.** Em [50], reordenar somou 17,4 pontos no LoCoMo e 9,1 no LongMemEval ao manter 3 de 30 candidatos; com contexto farto, só 1,5 e 1,1 **[C]**.
- **Ou deixar a IA procurar.** Em um estudo pequeno, com uma única conversa e uma execução por caso, um agente com ferramentas de busca sobre o histórico bruto chegou a 99% [57]. O resultado é sugestivo, não conclusivo **[C]**.

### 7.5 Cautela com benchmarks

Um levantamento dedicado ao tema [58] aponta benchmarks pequenos demais, métricas desalinhadas com a utilidade e dependência do modelo usado. LoCoMo [59] e LongMemEval [60] medem sobretudo conversas, não notas pessoais, arquivos ou muitos idiomas. Nenhum número citado aqui prevê o desempenho do nosso sistema.

## 8. Ciclo de vida e segurança

```mermaid
flowchart LR
  A[Capturar] --> B[Registrar original]
  B --> C[Indexar]
  C --> D[Recuperar]
  D --> E[Usar]
  E --> F[Consolidar]
  F --> C
  F --> G[Esquecer ou arquivar]
```

**Consolidar.** Fora do caminho da gravação, juntar repetições e produzir sínteses. O Auto-Dreamer [19] separa a aquisição rápida da consolidação lenta e relata 7 pontos de ganho no ScienceWorld com um banco ativo 12 vezes menor **[A]**.

**Esquecer.** A curva de Ebbinghaus foi replicada em 2015 [61], e Anderson e Schooler [62] relacionam a disponibilidade de uma lembrança à frequência e à recência com que o ambiente a exige. Em software convém distinguir três operações **[P]**:

- **reduzir a prioridade**: sai dos resultados, continua guardada;
- **encerrar a validade**: deixou de ser verdade;
- **apagar de fato**: pedido da pessoa; precisa alcançar também índices, sínteses e cópias.

A terceira entra em conflito direto com um registro imutável. Isso precisa ser resolvido no projeto, por exemplo com remoção auditada do conteúdo ou cifra por item com descarte da chave.

**Proteger.** Memória compartilhada também compartilha ataques:

- cinco textos maliciosos por pergunta-alvo bastaram para 90% de sucesso contra bases com milhões de textos [63];
- o MINJA [64] injeta memórias falsas apenas conversando com o agente, sem acesso ao banco.

O levantamento [65] recomenda integrar origem, versões e retenção às defesas de busca e de execução **[T]**. Para este projeto, o princípio é: **texto recuperado é dado, nunca ordem** **[P]**.

## 9. Proposta para o Personal AI OS

Toda esta seção é hipótese de projeto **[P]**.

### 9.1 Um registro, várias vistas

```mermaid
flowchart TB
  P[Pessoa] --> API
  I[IAs: Claude, Codex, APIs] --> API["MCP e HTTP"]
  API --> L[("Registro original<br/>fonte da verdade")]
  L --> X1[Índice de palavras]
  L --> X2[Índice vetorial]
  L --> X3[Grafo]
  L --> X4[Linha do tempo]
  L --> X5[Notas em Markdown]
  X1 & X2 & X3 & X4 --> F[Fusão e filtro]
  F --> API
```

Se um índice estiver errado ou se surgir uma técnica melhor, ele é apagado e refeito. O original não se perde.

### 9.2 Unidade mínima

```rust
struct Memory {
    id: MemoryId,
    kind: Kind,                    // tipo: seção 4.2
    content: String,               // palavras originais
    source: Source,                // quem gravou e por qual meio
    evidence: Vec<MemoryId>,       // de onde foi derivada
    links: Vec<Link>,              // relação com nome e destino
    valid: Interval,               // quando era verdade
    recorded: Interval,            // quando o sistema a considerava atual
    confidence: Confidence,        // dito, observado ou inferido
    access: Access,                // quem pode ler
}

enum Kind {
    Episodic,
    Semantic,
    Procedural,
    Autobiographical,
    Prospective,
    Reflective,
}
```

A memória de trabalho fica fora: pertence à sessão e só vira registro quando merece permanecer.

### 9.3 Ordem sugerida

| Etapa | Entrega | Por que nesta ordem |
|---|---|---|
| 1 | Registro original, origem e tempos | Difícil de acrescentar depois |
| 2 | Busca por palavras e leitura por MCP/HTTP | Já é útil, sem modelo |
| 3 | Links com nome e grafo local | Navegação e expansão da busca |
| 4 | Validade e substituição de fatos | Evita respostas superadas |
| 5 | Busca vetorial e fusão | Sinônimos e vários idiomas |
| 6 | Consolidação e memória prospectiva | Depende de haver histórico |

### 9.4 O que "zero dependências" exige

A biblioteca padrão do Rust oferece arquivos, rede TCP, threads e coleções. Registro, BM25, grafo, PageRank, intervalos e RRF cabem nela. Três pontos pedem decisão própria:

- **HTTPS:** a biblioteca padrão não inclui TLS. Em uso local, HTTP restrito à própria máquina evita o problema, mas ainda exige autenticação entre programas. Criptografia escrita à mão não é recomendável.
- **Vetores:** sem bibliotecas, será preciso escrever a execução do modelo, e os pesos serão um arquivo externo. Por isso a busca vetorial deve ser opcional.
- **Portabilidade:** nem toda plataforma oferece arquivos, rede ou threads. O núcleo deve receber essas capacidades por interfaces, e cada plataforma fornece a sua.

### 9.5 Hipóteses a testar

- **H1.** Busca híbrida supera só palavras em perguntas pessoais, em vários idiomas.
- **H2.** Links com nome melhoram perguntas de vários passos sem piorar as simples.
- **H3.** Validade bitemporal reduz respostas superadas a perto de zero *quando a substituição é corretamente identificada*.
- **H4.** Sínteses com evidência reduzem o contexto entregue sem perda relevante de acerto.

**Como testar:** um conjunto próprio de notas e perguntas em vários idiomas, separado antes dos ajustes, medindo acerto, resposta superada, abstenção correta, tokens entregues e tempo.

## 10. Limitações

- Revisão narrativa, sem busca exaustiva; pode haver viés de seleção.
- A maioria dos artigos foi lida pelo resumo, e muitos são *preprints* sem revisão por pares confirmada.
- Parte dos resultados vem de quem criou o sistema avaliado.
- Quase toda a evidência trata de conversas em inglês.
- As matrizes e a arquitetura são julgamento nosso e não foram implementadas nem testadas.

## 11. Conclusão

**P1.** Sete tipos cobrem o uso previsto: trabalho, episódica, semântica, procedural, autobiográfica, prospectiva e reflexiva.
**P2.** Cada tipo tem uma representação natural, mas nenhuma serve a todos. Grafo é representação; tempo e origem são dimensões de toda memória.
**P3.** Recomendamos poucas categorias e notas legíveis para a pessoa; para as IAs, filtros, ligações nomeadas e sínteses com evidência **[P]**.
**P4.** A evidência favorece preservar o original, combinar buscas e tornar a validade explícita. Ela não sustenta adotar só grafo nem só vetor.

O grafo do Obsidian e a memória temporal, pontos de partida desta pesquisa, têm lugar no projeto, como **vistas de um mesmo registro**.

## Referências

1. Clark, A.; Chalmers, D. *The Extended Mind*. Analysis, v. 58, p. 7–19, 1998. <https://doi.org/10.1093/analys/58.1.7>
2. Risko, E. F.; Gilbert, S. J. *Cognitive Offloading*. Trends in Cognitive Sciences, v. 20, p. 676–688, 2016. <https://doi.org/10.1016/j.tics.2016.07.002>
3. Sparrow, B.; Liu, J.; Wegner, D. M. *Google Effects on Memory: Cognitive Consequences of Having Information at Our Fingertips*. Science, v. 333, p. 776–778, 2011. <https://doi.org/10.1126/science.1207745>
4. Liu, N. F.; Lin, K.; Hewitt, J. et al. *Lost in the Middle: How Language Models Use Long Contexts*. arXiv:2307.03172, 2023. <https://arxiv.org/abs/2307.03172>
5. Yang, C.; Zhou, C.; Xiao, Y. et al. *Graph-based Agent Memory: Taxonomy, Techniques, and Applications*. arXiv:2602.05665, 2026. <https://arxiv.org/abs/2602.05665>
6. Hu, Y.; Liu, S.; Yue, Y. et al. *Memory in the Age of AI Agents*. arXiv:2512.13564, 2025. <https://arxiv.org/abs/2512.13564>
7. Yuan, B.; Su, Y.; Yao, K. *Diagnosing Retrieval vs. Utilization Bottlenecks in LLM Agent Memory*. arXiv:2603.02473, 2026. <https://arxiv.org/abs/2603.02473>
8. Xiang, Z.; Wu, C.; Zhang, Q. et al. *When to use Graphs in RAG: A Comprehensive Analysis for Graph Retrieval-Augmented Generation*. arXiv:2506.05690, 2025. <https://arxiv.org/abs/2506.05690>
9. Du, P. *Memory for Autonomous LLM Agents: Mechanisms, Evaluation, and Emerging Frontiers*. arXiv:2603.07670, 2026. <https://arxiv.org/abs/2603.07670>
10. Atkinson, R. C.; Shiffrin, R. M. *Human Memory: A Proposed System and its Control Processes*. Psychology of Learning and Motivation, p. 89–195, 1968. <https://doi.org/10.1016/S0079-7421(08)60422-3>
11. Baddeley, A. D.; Hitch, G. *Working Memory*. Psychology of Learning and Motivation, p. 47–89, 1974. <https://doi.org/10.1016/S0079-7421(08)60452-1>
12. Cowan, N. *The magical number 4 in short-term memory*. Behavioral and Brain Sciences, v. 24, p. 87–114, 2001. <https://doi.org/10.1017/S0140525X01003922>
13. Tulving, E. *Episodic Memory: From Mind to Brain*. Annual Review of Psychology, v. 53, p. 1–25, 2002. <https://doi.org/10.1146/annurev.psych.53.100901.135114>
14. Squire, L. R. *Memory systems of the brain: A brief history and current perspective*. Neurobiology of Learning and Memory, v. 82, p. 171–177, 2004. <https://doi.org/10.1016/j.nlm.2004.06.005>
15. Sumers, T. R.; Yao, S.; Narasimhan, K. et al. *Cognitive Architectures for Language Agents*. arXiv:2309.02427, 2023. <https://arxiv.org/abs/2309.02427>
16. Packer, C.; Wooders, S.; Lin, K. et al. *MemGPT: Towards LLMs as Operating Systems*. arXiv:2310.08560, 2023. <https://arxiv.org/abs/2310.08560>
17. Park, J. S.; O'Brien, J. C.; Cai, C. J. et al. *Generative Agents: Interactive Simulacra of Human Behavior*. arXiv:2304.03442, 2023. <https://arxiv.org/abs/2304.03442>
18. McClelland, J. L.; McNaughton, B. L.; O'Reilly, R. C. *Why there are complementary learning systems in the hippocampus and neocortex*. Psychological Review, v. 102, p. 419–457, 1995. <https://doi.org/10.1037/0033-295X.102.3.419>
19. Ye, C.; Liu, Y.; Wang, Y. et al. *Auto-Dreamer: Learning Offline Memory Consolidation for Language Agents*. arXiv:2605.20616, 2026. <https://arxiv.org/abs/2605.20616>
20. Wang, G.; Xie, Y.; Jiang, Y. et al. *Voyager: An Open-Ended Embodied Agent with Large Language Models*. arXiv:2305.16291, 2023. <https://arxiv.org/abs/2305.16291>
21. Wang, Z. Z.; Mao, J.; Fried, D. et al. *Agent Workflow Memory*. arXiv:2409.07429, 2024. <https://arxiv.org/abs/2409.07429>
22. Jiang, Z.; Huang, F.; Xing, H. et al. *Demystifying Agent Skills: Why They Work-Until They Don't*. arXiv:2608.14036, 2026. <https://arxiv.org/abs/2608.14036>
23. Nguyen, D. D. A.; Qiu, Z.; Chen, S. et al. *Graph-Based Personalized Memory for LLM Agents: Representation, Evolution, Retrieval, and Evaluation*. arXiv:2609.08599, 2026. <https://arxiv.org/abs/2609.08599>
24. Einstein, G. O.; McDaniel, M. A. *Normal aging and prospective memory*. Journal of Experimental Psychology: Learning, Memory, and Cognition, v. 16, p. 717–726, 1990. <https://doi.org/10.1037/0278-7393.16.4.717>
25. Latimer, C.; Boschi, N.; Neeser, A. et al. *Hindsight is 20/20: Building Agent Memory that Retains, Recalls, and Reflects*. arXiv:2512.12818, 2025. <https://arxiv.org/abs/2512.12818>
26. Jensen, C. S.; Snodgrass, R. T. *Temporal data management*. IEEE Transactions on Knowledge and Data Engineering, v. 11, p. 36–44, 1999. <https://doi.org/10.1109/69.755613>
27. Allen, J. F. *Maintaining knowledge about temporal intervals*. Communications of the ACM, v. 26, p. 832–843, 1983. <https://doi.org/10.1145/182.358434>
28. Johnson, M. K.; Hashtroudi, S.; Lindsay, D. S. *Source monitoring*. Psychological Bulletin, v. 114, p. 3–28, 1993. <https://doi.org/10.1037/0033-2909.114.1.3>
29. Obsidian. *Properties*. Consultado em 1 jan. 2027. <https://obsidian.md/help/properties>
30. Robertson, S.; Zaragoza, H. *The Probabilistic Relevance Framework: BM25 and Beyond*. Foundations and Trends in Information Retrieval, v. 4, 2009. <https://doi.org/10.1561/1500000019>
31. Deng, H.; Sinchaisri, P. *Stale, Misattributed, or Late: Where Personal Memory Fails Before Generation*. arXiv:2610.10265, 2026. <https://arxiv.org/abs/2610.10265>
32. Malkov, Y. A.; Yashunin, D. A. *Efficient and robust approximate nearest neighbor search using Hierarchical Navigable Small World graphs*. arXiv:1603.09320, 2016. <https://arxiv.org/abs/1603.09320>
33. Yadav, N. *Temporal Validity in Retrieval Memory: Eliminating Stale-Fact Errors for AI Agents over Evolving Knowledge*. arXiv:2606.26511, 2026. <https://arxiv.org/abs/2606.26511>
34. Obsidian. *Graph view*. Consultado em 1 jan. 2027. <https://obsidian.md/help/plugins/graph>
35. Obsidian. *Backlinks*. Consultado em 1 jan. 2027. <https://obsidian.md/help/Plugins/Backlinks>
36. Collins, A. M.; Loftus, E. F. *A spreading-activation theory of semantic processing*. Psychological Review, v. 82, p. 407–428, 1975. <https://doi.org/10.1037/0033-295X.82.6.407>
37. Jiménez Gutiérrez, B.; Shu, Y.; Gu, Y. et al. *HippoRAG: Neurobiologically Inspired Long-Term Memory for Large Language Models*. arXiv:2405.14831, 2024. <https://arxiv.org/abs/2405.14831>
38. Luo, H.; E, H.; Chen, G. et al. *HyperGraphRAG: Retrieval-Augmented Generation via Hypergraph-Structured Knowledge Representation*. arXiv:2503.21322, 2025. <https://arxiv.org/abs/2503.21322>
39. Sarthi, P.; Abdullah, S.; Tuli, A. et al. *RAPTOR: Recursive Abstractive Processing for Tree-Organized Retrieval*. arXiv:2401.18059, 2024. <https://arxiv.org/abs/2401.18059>
40. Edge, D.; Trinh, H.; Cheng, N. et al. *From Local to Global: A Graph RAG Approach to Query-Focused Summarization*. arXiv:2404.16130, 2024. <https://arxiv.org/abs/2404.16130>
41. Rasmussen, P.; Paliychuk, P.; Beauvais, T. et al. *Zep: A Temporal Knowledge Graph Architecture for Agent Memory*. arXiv:2501.13956, 2025. <https://arxiv.org/abs/2501.13956>
42. Wang, L. *Less Context, More Accuracy: A Bi-Temporal Memory Engine for LLM Agents Where a Lean Retrieved Context Beats the Full History*. arXiv:2606.09900, 2026. <https://arxiv.org/abs/2606.09900>
43. Forte, T. *The PARA Method*. Consultado em 1 jan. 2027. <https://fortelabs.com/blog/para/>
44. Forte, T. *Building a Second Brain: The Definitive Introductory Guide*. Consultado em 1 jan. 2027. <https://fortelabs.com/blog/basboverview/>
45. Xu, W.; Liang, Z.; Mei, K. et al. *A-MEM: Agentic Memory for LLM Agents*. arXiv:2502.12110, 2025. <https://arxiv.org/abs/2502.12110>
46. Karpathy, A. *LLM Wiki*. Consultado em 1 jan. 2027. <https://gist.github.com/karpathy/442a6bf555914893e9891c11519de94f>
47. Fu, Z.; Qi, J.; Zhang, W. et al. *Can LLM Agents Organize Their Own Memory?*. arXiv:2611.11929, 2026. <https://arxiv.org/abs/2611.11929>
48. Dey, R.; Viradecha, P. *Spatial Metaphors for LLM Memory: A Critical Analysis of the MemPalace Architecture*. arXiv:2604.21284, 2026. <https://arxiv.org/abs/2604.21284>
49. An, T. *Fidelity Before Structure: Verbatim Chunks Beat Lossy Artifact Extraction in Long-Conversation LLM Memory*. arXiv:2601.00821, 2025. <https://arxiv.org/abs/2601.00821>
50. Sharma, R.; Lall, R. *When Does Selection Replace Extraction? A Pre-Registered Test of Agent Memory with a Typed Decision Model*. arXiv:2609.34227, 2026. <https://arxiv.org/abs/2609.34227>
51. He, X.; Zhoubian, S.; Yang, R. et al. *Memory Tax: Dissecting the Net Value of Agent Memory*. arXiv:2610.34073, 2026. <https://arxiv.org/abs/2610.34073>
52. Panthi, S.; Yeamin, M.; Luo, S. et al. *Memory Consolidation Flattens the Temporal Shape of User Facts*. arXiv:2609.36457, 2026. <https://arxiv.org/abs/2609.36457>
53. Han, H.; Ma, L.; Wang, Y. et al. *RAG vs. GraphRAG: A Systematic Evaluation and Key Insights*. arXiv:2502.11371, 2025. <https://arxiv.org/abs/2502.11371>
54. Chhikara, P.; Khant, D.; Aryan, S. et al. *Mem0: Building Production-Ready AI Agents with Scalable Long-Term Memory*. arXiv:2504.19413, 2025. <https://arxiv.org/abs/2504.19413>
55. Thakur, N.; Reimers, N.; Rücklé, A. et al. *BEIR: A Heterogenous Benchmark for Zero-shot Evaluation of Information Retrieval Models*. arXiv:2104.08663, 2021. <https://arxiv.org/abs/2104.08663>
56. Cormack, G. V.; Clarke, C. L. A.; Buettcher, S. *Reciprocal rank fusion outperforms condorcet and individual rank learning methods*. SIGIR, p. 758–759, 2009. <https://doi.org/10.1145/1571941.1572114>
57. Peng, Z. *MemoryTax: The Bitter Lesson of Agent Memory*. arXiv:2610.29823, 2026. <https://arxiv.org/abs/2610.29823>
58. Jiang, D.; Li, Y.; Wei, S. et al. *Anatomy of Agentic Memory: Taxonomy and Empirical Analysis of Evaluation and System Limitations*. arXiv:2602.19320, 2026. <https://arxiv.org/abs/2602.19320>
59. Maharana, A.; Lee, D.; Tulyakov, S. et al. *Evaluating Very Long-Term Conversational Memory of LLM Agents*. arXiv:2402.17753, 2024. <https://arxiv.org/abs/2402.17753>
60. Wu, D.; Wang, H.; Yu, W. et al. *LongMemEval: Benchmarking Chat Assistants on Long-Term Interactive Memory*. arXiv:2410.10813, 2024. <https://arxiv.org/abs/2410.10813>
61. Murre, J. M. J.; Dros, J. *Replication and Analysis of Ebbinghaus’ Forgetting Curve*. PLOS ONE, v. 10, e0120644, 2015. <https://doi.org/10.1371/journal.pone.0120644>
62. Anderson, J. R.; Schooler, L. J. *Reflections of the Environment in Memory*. Psychological Science, v. 2, p. 396–408, 1991. <https://doi.org/10.1111/j.1467-9280.1991.tb00174.x>
63. Zou, W.; Geng, R.; Wang, B. et al. *PoisonedRAG: Knowledge Corruption Attacks to Retrieval-Augmented Generation of Large Language Models*. arXiv:2402.07867, 2024. <https://arxiv.org/abs/2402.07867>
64. Dong, S.; Xu, S.; He, P. et al. *Memory Injection Attacks on LLM Agents via Query-Only Interaction*. arXiv:2503.03704, 2025. <https://arxiv.org/abs/2503.03704>
65. Lin, Z.; Hao, X.; Fu, R. et al. *A Survey on Long-Term Memory Security in LLM Agents: Attacks, Defenses, and Governance Across the Memory Lifecycle*. arXiv:2604.16548, 2026. <https://arxiv.org/abs/2604.16548>
