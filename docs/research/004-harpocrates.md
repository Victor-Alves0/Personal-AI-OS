# Harpócrates: criptografia pós-quântica, híbrida e suas implementações

**Estudo 004** · 1 de janeiro de 2027 · Revisão narrativa da literatura · Continua o [estudo 003, Hermes](003-hermes.md)

> Harpócrates era, para os gregos, o deus do silêncio e dos segredos.

## Resumo

**Contexto.** O projeto terá criptografia em repouso, híbrida e pós-quântica, aberta por senha.
**Objetivo.** Explicar o que o computador quântico ameaça, como funciona a proteção híbrida, o estado das implementações e o que isso exige de um cofre local.
**Método.** Revisão narrativa de normas, comunicados oficiais, artigos e documentação de bibliotecas até 1 de janeiro de 2027.
**Resultados.** (1) A ameaça quântica atinge a criptografia de **chave pública**; cifras simétricas como AES-256 continuam adequadas. (2) Um cofre aberto só por senha pode dispensar chave pública, e então já resiste ao ataque quântico conhecido. (3) O híbrido é necessário onde houver chave pública: outro aparelho, recuperação, compartilhamento e rede. (4) Em 30 de dezembro de 2026, o NIST declarou obsoletas as curvas elípticas menores que 384 bits, o que pesa na escolha da metade clássica. (5) As falhas práticas que encontramos estão nas implementações, não na matemática.
**Conclusão.** Propomos um núcleo simétrico com Argon2id, híbrido apenas nos caminhos de chave pública, formato que permita trocar algoritmos e nenhuma criptografia inventada por nós.

**Palavras-chave:** ML-KEM, híbrido, X-Wing, Argon2id, criptografia em repouso, tempo constante, Rust.

## Sumário

1. [Introdução](#1-introdução)
2. [Método](#2-método)
3. [O que o computador quântico ameaça](#3-o-que-o-computador-quântico-ameaça)
4. [Os padrões pós-quânticos](#4-os-padrões-pós-quânticos)
5. [O que é híbrido](#5-o-que-é-híbrido)
6. [O que mudou em dezembro de 2026](#6-o-que-mudou-em-dezembro-de-2026)
7. [Criptografia em repouso](#7-criptografia-em-repouso)
8. [Implementações](#8-implementações)
9. [Onde as implementações falham](#9-onde-as-implementações-falham)
10. [Síntese para o Personal AI OS](#10-síntese-para-o-personal-ai-os)
11. [Limitações](#11-limitações)
12. [Conclusão](#12-conclusão)
13. [Referências](#referências)

## 1. Introdução

**Perguntas de pesquisa**

- **P1.** O que precisa de proteção pós-quântica e o que já está protegido?
- **P2.** Como combinar o clássico e o pós-quântico sem enfraquecer nenhum?
- **P3.** Que implementações existem, sobretudo em Rust, e quão confiáveis são?
- **P4.** O que isso significa para um cofre local sem dependências externas?

Dois termos se confundem. **Criptografia híbrida**, no sentido antigo, é usar chave pública para proteger uma chave simétrica. Aqui, **híbrido** significa combinar um algoritmo **clássico** e um **pós-quântico**, de modo que seja preciso quebrar os dois.

## 2. Método

Revisão **narrativa**, não sistemática. Foram consultados no texto original, por busca dos trechos relevantes: as normas do NIST, a diretriz alemã do BSI, o comunicado conjunto dos EUA e o parecer do CIRG, grupo de especialistas em incidentes criptográficos. Os artigos foram lidos pelo resumo, e [1] também por trechos. O estado das bibliotecas vem de seus próprios repositórios. Não auditamos nem executamos nenhuma delas.

Marcação: **[C]** medição ou análise comparativa; **[A]** afirmação dos autores ou mantenedores; **[T]** norma, teoria ou documentação; **[P]** proposta nossa, sem teste.

## 3. O que o computador quântico ameaça

| Tipo | Exemplos | Ameaça quântica conhecida |
|---|---|---|
| Chave pública clássica | RSA, curvas elípticas | **Quebra**, pelo algoritmo de Shor |
| Cifra simétrica | AES, ChaCha20 | Pequena: o algoritmo de Grover ajuda pouco na prática |
| Função de resumo | SHA-256, SHA-3 | Pequena |
| Senha fraca | qualquer uma | Já é quebrada **hoje**, por computador comum |

O NIST afirma que provavelmente Grover trará pouca ou nenhuma vantagem contra o AES, e que aplicações podem continuar com chaves de 128, 192 ou 256 bits [2] **[T]**. Usar 256 bits é margem adicional barata, não obrigação.

**Quando?** Ninguém sabe. As estimativas de recursos caem:

- RSA-2048 em menos de uma semana com **menos de um milhão** de qubits físicos [3], contra 20 milhões na estimativa de 2019 do mesmo autor **[T]**;
- curva P-256 em alguns dias com cerca de **26 mil** qubits atômicos, sob hipóteses que os autores consideram plausíveis, com desafios de engenharia consideráveis [4] **[T]**.

São cálculos no papel, não demonstrações. O motivo para agir antes é o ataque de **guardar agora e decifrar depois**: quem copiar hoje um arquivo protegido por chave pública clássica pode esperar. Para memórias pessoais, que devem durar décadas, isso importa.

## 4. Os padrões pós-quânticos

| Norma | Algoritmo | Para quê | Base matemática |
|---|---|---|---|
| FIPS 203 | **ML-KEM** | Estabelecer chave | Reticulados |
| FIPS 204 | **ML-DSA** | Assinar | Reticulados |
| FIPS 205 | **SLH-DSA** | Assinar | Funções de resumo |
| Em padronização | HQC | Estabelecer chave | Códigos |
| Em padronização | Falcon | Assinar | Reticulados |

Um **KEM** não cifra o arquivo. Ele cria um segredo entre quem protege e quem tem a chave privada; esse segredo protege a chave simétrica, que cifra os dados.

Tamanhos do ML-KEM, em bytes [5] **[T]**:

| Conjunto | Chave pública | Texto cifrado | Categoria de segurança |
|---|--:|--:|:-:|
| ML-KEM-512 | 800 | 768 | 1 |
| **ML-KEM-768** | 1.184 | 1.088 | 3 |
| ML-KEM-1024 | 1.568 | 1.568 | 5 |

O NIST recomenda o 768 como padrão. Em um cofre, a diferença para o 1024 é de menos de 900 bytes por destinatário: irrelevante.

## 5. O que é híbrido

```mermaid
flowchart LR
  A["Parte clássica<br/>curva elíptica"] --> C{{"Combinador<br/>função de resumo"}}
  B["Parte pós-quântica<br/>ML-KEM"] --> C
  T["Textos cifrados, chaves públicas<br/>e rótulo do contexto"] --> C
  C --> K["Uma única chave"]
  K --> D["Protege a chave do cofre"]
```

**Por que combinar.** O clássico foi estudado por décadas, mas cai diante de um computador quântico. O pós-quântico resiste, mas é novo. Combinados, o resultado deve permanecer seguro enquanto **um** deles resistir.

**O combinador é a parte delicada.** O NIST alerta que simplesmente derivar a chave dos dois segredos, sem mais nada, **não preserva** a segurança contra ataques ativos quando só um dos componentes a oferece [6] **[T]**. Construções cuidadosas incluem também textos cifrados e chaves públicas. Por isso não se inventa combinador próprio.

| Construção | Partes | Situação |
|---|---|---|
| **X-Wing** [7][8] | X25519 + ML-KEM-768 | Rascunho individual, versão 11. Chave pública de 1.216 bytes. O combinador vale só para esse par |
| **HPKE pós-quântico** [9] | ML-KEM-768 com X25519 ou P-256; **ML-KEM-1024 com P-384** | Rascunho de grupo de trabalho do IETF |
| **TLS 1.3** [10] | X25519MLKEM768, SecP256r1MLKEM768, SecP384r1MLKEM1024 | **RFC 10024**, agosto de 2026 |

**Há consenso sobre o híbrido?** Não total. O BSI alemão recomenda, por enquanto, **só** o uso híbrido dos métodos pós-quânticos [11]. O NCSC britânico considera o híbrido uma medida **provisória**, se adotado [12]. Ambos tratam de sistemas em geral. Em um cofre, o custo é pequeno e nos parece compensar **[P]**.

## 6. O que mudou em dezembro de 2026

Esta seção é a mais sujeita a envelhecer.

**Contra os reticulados.** Em 30 de novembro, a Anthropic publicou um algoritmo quântico mais rápido, em teoria, para certos problemas de reticulados. Os próprios autores dizem que **não é prático** para os parâmetros do ML-KEM e do ML-DSA [13] **[A]**. O CIRG avaliou que ele exige muito mais computação que os ataques já conhecidos, mas espera melhorias. Recomenda continuar a migração, usar **o maior nível de segurança viável**, híbridos com bases matemáticas diferentes e sistemas que permitam **trocar algoritmos rapidamente** [14] **[T]**.

**Contra as curvas elípticas.** Em 30 de dezembro, agências dos EUA recomendaram migração acelerada de alguns algoritmos, entre eles a criptografia de **curvas elípticas de corpo primo que não sejam P-384 ou P-521** [15] **[T]**. O NIST mudou o calendário no mesmo dia [16]:

| Data | Curvas menores que 384 bits | P-384 e maiores, RSA |
|---|---|---|
| Agora | Obsoletas | Aceitas |
| Após 2027 | Proibidas em novos usos | Aceitas |
| Após 2028 | Proibidas | Obsoletas |
| Após 2032 | Proibidas | Proibidas, conforme planejado |

O calendário substitui as datas de 2030 e 2035 publicadas em outubro. Vale para quem segue as regras americanas, mas é um sinal técnico para todos.

**O que não se sabe.** O comunicado cita descobertas matemáticas, sem publicar a técnica nem quanta segurança se perde. X25519 não aparece nominalmente, mas é uma curva de corpo primo de 255 bits e cabe na descrição. Não há afirmação oficial de que P-384 seja segura a longo prazo; ela só ficou fora da lista.

**Consequência.** O par com X25519 não fica inútil: enquanto o ML-KEM resistir, o segredo resiste. O que enfraquece é o **seguro** que a metade clássica oferece. Para um projeto novo, ML-KEM-1024 com P-384 combina melhor com os avisos atuais **[P]**.

## 7. Criptografia em repouso

### 7.1 O cofre só com senha

```mermaid
flowchart TD
  S[Senha] --> KDF["Argon2id<br/>lento de propósito"]
  KDF --> KEK[Chave que protege chaves]
  KEK --> M[Chave do cofre, aleatória, 256 bits]
  M --> R[Registro cifrado e autenticado]
  H["Chave híbrida<br/>outro aparelho ou recuperação"] -. opcional .-> M
```

O caminho da senha é **todo simétrico**: o ataque de Shor não tem onde agir. **Acrescentar um KEM entre a senha e os dados não aumenta a segurança**, porque a chave privada teria de ser guardada sob a mesma senha.

O híbrido é necessário na linha pontilhada, quando há chave pública:

- abrir o cofre em **outro aparelho**;
- chave de **recuperação** guardada fora;
- **cópia de segurança** feita por quem não pode lê-la;
- **receber notas com o cofre fechado**: a IA grava com a chave pública, e só a senha permite ler;
- conexão de rede, por TLS.

### 7.2 O elo mais fraco

Um estudo de dezembro de 2026 examinou 18 gerenciadores de senhas. Em alguns, a chave privada do cofre pode ser alcançada por uma chave pública clássica. Dos sete que guardam o cofre em servidor usando só chaves simétricas, **cinco** reabrem um caminho clássico pela recuperação de conta, dois deles por inferência dos autores. E uma proteção pós-quântica colocada **ao lado** de uma clássica não protege nada [1] **[C]**.

Regra: **todos** os caminhos até a chave do cofre precisam ser simétricos ou híbridos. O formato do *age* segue o princípio, ao recomendar não misturar destinatários pós-quânticos e clássicos no mesmo arquivo [17] **[T]**.

### 7.3 Senha

É o ponto mais exposto: quem copiar o arquivo pode testar senhas sem limite, com computadores comuns.

| Recomendação para Argon2id | Memória | Passagens | Paralelismo |
|---|--:|--:|--:|
| RFC 9106, primeira opção [18] | 2 GiB | 1 | 4 |
| RFC 9106, segunda opção [18] | 64 MiB | 3 | 4 |
| OWASP, mínimo [19] | 19 MiB | 2 | 1 |

Como o cofre abre poucas vezes ao dia, cabe um valor alto, ajustado ao computador. Os parâmetros ficam gravados no arquivo para poderem subir.

### 7.4 Registro que só cresce

Cifrar o arquivo inteiro a cada nota seria lento. Alternativa **[P]**: cifrar **cada registro** com autenticação e ligar cada um ao anterior, para detectar alteração, troca de ordem ou remoção no meio. Dois cuidados:

- **Número único por registro.** Repetir esse número com a mesma chave quebra a proteção de cifras como ChaCha20-Poly1305 [20].
- **Corte no final.** O encadeamento não revela sozinho que as últimas linhas sumiram ou que o arquivo todo foi trocado por uma cópia antiga.

O *age* resolve o caso de arquivos fechados com blocos de 64 KiB e marca de último bloco [17].

Mesmo cifrado, o arquivo revela tamanho, quantidade de registros e data de mudança.

### 7.5 Bloqueio automático

O Bitwarden oferece fechar após um tempo, por inatividade, suspensão, bloqueio da tela ou reinício, entre outras opções conforme o aparelho. Avisa que a opção "nunca" guarda a chave **sem cifra** no aparelho [21] **[T]**.

Ao bloquear, o programa deve apagar da memória as chaves, as notas decifradas e o índice de busca. Com o cofre aberto, um programa malicioso na mesma conta ainda pode ler tudo: **a criptografia em repouso protege o cofre fechado**.

## 8. Implementações

Situação em 1 de janeiro de 2027, segundo os próprios projetos **[A]**:

| Projeto | Linguagem | Pontos fortes | Ressalvas |
|---|---|---|---|
| **libcrux-ml-kem** 0.0.13 [22] | Rust | Verificação formal do código; versões portátil e otimizadas; licença Apache-2.0 | Versão ainda 0.0; o binário final não é verificado contra vazamento por tempo |
| **RustCrypto ml-kem** 0.3.8 [23] | Rust puro | Muito usado, licença dupla MIT/Apache | **Nunca auditado de forma independente** |
| **RustCrypto x-wing** 0.1.1 [24] | Rust puro | Híbrido pronto | Segue a versão 06 do rascunho, que já está na 11 |
| **aws-lc-rs** 1.20 [25] | Rust sobre C e assembly | Opção com módulo validado FIPS | Exige compilar C; portabilidade menor |
| **mlkem-native** 2.1 [26] | C e assembly | Prova formal de segurança de memória no C e de tempo constante no assembly | Não é Rust |
| **age** 1.4 [27] | Go | Formato simples, híbrido nativo | Formato de arquivo, não de registro que cresce |

Como referência de formato e de boas decisões, o *age* é o mais útil. Como referência de código em Rust, o libcrux.

## 9. Onde as implementações falham

| Falha | Exemplo |
|---|---|
| **Tempo revela o segredo** | KyberSlash: uma divisão no código dependia do segredo; chaves recuperadas em minutos a horas em processadores pequenos [28] **[C]**. Problema semelhante apareceu no `ml-dsa` da RustCrypto, já corrigido [29] |
| **O compilador desfaz a proteção** | Um estudo com 44.604 alvos achou operações dependentes do segredo introduzidas pelo compilador em bibliotecas respeitadas [30] **[C]** |
| **Entrada não conferida** | `pqcrypto-mlkem` não fazia verificações exigidas pela norma; sem correção e sem manutenção [31] |
| **Entrada malformada derruba o programa** | `libcrux-kem` com chaves curtas demais, corrigido [32] |
| **Aleatoriedade fraca** | Anula tudo. Deve vir do sistema operacional |

Duas lições. Mesmo código verificado teve defeitos nas bordas. E **passar nos testes oficiais não prova segurança**: eles mostram que o resultado está certo, não que o tempo de execução guarda silêncio.

## 10. Síntese para o Personal AI OS

Hipótese de projeto **[P]**.

| Parte | Escolha inicial | Motivo | Confiança |
|---|---|---|---|
| Dados | Cifra autenticada com chave de 256 bits; ChaCha20-Poly1305 como candidata | Boa em Rust puro, sem instruções especiais | Alta |
| Senha | Argon2id, 64 MiB ou mais, ajustado ao aparelho | Ponto mais atacável | Alta |
| Caminho da senha | Só simétrico | Já resiste ao ataque quântico conhecido | Alta |
| Caminhos de chave pública | Híbrido, **ML-KEM-1024 + P-384**, construção de norma pública | Maior nível e curva fora da lista | Média |
| Alternativa | ML-KEM-768 + X25519 | Mais simples e mais usada | Média |
| Formato | Versão e algoritmo gravados no arquivo, e troca do cofre inteiro | O campo mudou duas vezes em um mês | Alta |
| Assinaturas | Nenhuma por enquanto | Um cofre pessoal não precisa delas | Média |

P-384 tem um preço: é mais difícil de implementar com segurança que X25519. Não há razão para decidir antes de existir o primeiro caminho de chave pública. **A primeira versão do cofre pode ser só simétrica**, com espaço no formato para o híbrido.

### O conflito com "zero dependências"

O projeto quer zero dependências externas, mas escrever criptografia própria é onde mais se erra (seção 9). Há três saídas:

| Saída | Vantagem | Risco |
|---|---|---|
| **A. Escrever tudo** | Pureza total | Alto: vazamentos por tempo que nenhum teste comum mostra |
| **B. Copiar código verificado para o repositório** | Nada é baixado ao compilar, versão fixa e conferível | Médio: acompanhar correções é nossa tarefa |
| **C. Abrir exceção para bibliotecas de criptografia** | Correções chegam facilmente | Médio: passa a haver dependências |

**Recomendamos a B**, com origem, versão e licença registradas, testes oficiais e verificação periódica de avisos. Ela preserva a intenção de zero dependências sem inventar criptografia. A aleatoriedade vem sempre do sistema operacional. O gerador da biblioteca padrão do Rust ainda é experimental, então será preciso código específico por plataforma.

### Hipóteses a testar

- **H12.** Argon2id com 256 MiB abre o cofre em menos de 1 segundo no computador do usuário.
- **H13.** Cifrar registro por registro acrescenta menos de 1 ms por gravação.
- **H14.** O formato permite trocar o algoritmo de um cofre de 50 mil notas em menos de 10 segundos, sem perda.

Os limiares são metas nossas, não resultados da literatura.

## 11. Limitações

- Revisão narrativa, sujeita a viés de seleção; a maioria dos artigos foi lida pelo resumo.
- **O quadro de dezembro de 2026 está incompleto**: a técnica contra curvas elípticas não é pública, e os avisos podem mudar.
- Não obtivemos o texto original das posições da ANSSI francesa e da CNSA 2.0 americana; ficaram de fora.
- X-Wing e HPKE pós-quântico são rascunhos e podem mudar.
- Não houve auditoria nem medição de desempenho.
- Este estudo não substitui a revisão de um especialista antes de confiar dados sensíveis ao sistema.

## 12. Conclusão

**P1.** Precisa de proteção nova tudo o que usa chave pública. O cofre aberto por senha já está protegido, se a senha for forte.
**P2.** Com uma construção publicada, que misture os dois segredos e seu contexto. Nunca com receita própria.
**P3.** Há boas opções em Rust. A mais verificada é o libcrux; nenhuma dispensa cautela.
**P4.** Começar simétrico, reservar lugar para o híbrido e trazer código verificado para dentro do repositório.

Em uma frase: **senha forte, núcleo simétrico, híbrido em toda chave pública e algoritmos fáceis de trocar.**

## Referências

1. Shaw, A. *Which "Post-Quantum"? Measuring What Password Managers' Post-Quantum Claims Protect*. arXiv:2612.50981, 2026. <https://arxiv.org/abs/2612.50981>
2. NIST. *Post-Quantum Cryptography: FAQs*. Consultado em 1 jan. 2027. <https://csrc.nist.gov/projects/post-quantum-cryptography/faqs>
3. Gidney, C. *How to factor 2048 bit RSA integers with less than a million noisy qubits*. arXiv:2505.15917, 2025. <https://arxiv.org/abs/2505.15917>
4. Cain, M.; Xu, Q.; King, R. et al. *Shor's algorithm is possible with as few as 10,000 reconfigurable atomic qubits*. arXiv:2603.28627, 2026. <https://arxiv.org/abs/2603.28627>
5. NIST. *FIPS 203: Module-Lattice-Based Key-Encapsulation Mechanism Standard, 2024*. Consultado em 1 jan. 2027. <https://csrc.nist.gov/pubs/fips/203/final>
6. Alagic, G. et al. *NIST SP 800-227: Recommendations for Key-Encapsulation Mechanisms, 2025*. Consultado em 1 jan. 2027. <https://csrc.nist.gov/pubs/sp/800/227/final>
7. Connolly, D.; Schwabe, P.; Westerbaan, B. *X-Wing: general-purpose hybrid post-quantum KEM, rascunho 11*. Consultado em 1 jan. 2027. <https://datatracker.ietf.org/doc/draft-connolly-cfrg-xwing-kem/>
8. Barbosa, M.; Connolly, D.; Duarte, J. D. et al. *X-Wing: The Hybrid KEM You’ve Been Looking For. ePrint 2024/039*. Consultado em 1 jan. 2027. <https://eprint.iacr.org/2024/039>
9. IETF HPKE. *Post-Quantum and Post-Quantum/Traditional Hybrid Algorithms for HPKE, rascunho 05*. Consultado em 1 jan. 2027. <https://datatracker.ietf.org/doc/draft-ietf-hpke-pq/>
10. Kwiatkowski, K.; Kampanakis, P.; Westerbaan, B. E.; Stebila, D. *Post-Quantum Traditional (PQ/T) Hybrid Key Agreement Mechanisms for TLS 1.3*. RFC 10024, 2026. <https://www.rfc-editor.org/rfc/rfc10024.html>
11. BSI. *TR-02102-1: Cryptographic Mechanisms, versão 2026-01*. Consultado em 1 jan. 2027. <https://www.bsi.bund.de/SharedDocs/Downloads/EN/BSI/Publications/TechGuidelines/TG02102/BSI-TR-02102-1.pdf?__blob=publicationFile>
12. NCSC. *Next steps in preparing for post-quantum cryptography*. Consultado em 1 jan. 2027. <https://www.ncsc.gov.uk/paper/next-steps-in-preparing-for-post-quantum-cryptography>
13. Anthropic. *Galactic quasi-polynomial quantum algorithms for integral and module lattices, 2026*. Consultado em 1 jan. 2027. <https://github.com/anthropics/formal-math/tree/main/lattices>
14. CIRG. *Initial Assessment of Anthropic’s Findings on Lattice Cryptography, 2026*. Consultado em 1 jan. 2027. <https://cirg.org/statements/1/>
15. ODNI; ONCD; NSA; CISA; NIST. *USG Follow-Up Joint Statement on Post-Quantum Cryptography, 30 dez. 2026*. Consultado em 1 jan. 2027. <https://www.nist.gov/news-events/news/2026/12/usg-follow-joint-statement-post-quantum-cryptography>
16. NIST. *Cryptographic Transitions: Timelines*. Consultado em 1 jan. 2027. <https://csrc.nist.gov/projects/crypto-transitions/timelines>
17. C2SP. *The age file encryption format*. Consultado em 1 jan. 2027. <https://github.com/C2SP/C2SP/blob/main/age.md>
18. Biryukov, A.; Dinu, D.; Khovratovich, D.; Josefsson, S. *Argon2 Memory-Hard Function*. RFC 9106, 2021. <https://www.rfc-editor.org/rfc/rfc9106.html>
19. OWASP. *Password Storage Cheat Sheet*. Consultado em 1 jan. 2027. <https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html>
20. Nir, Y.; Langley, A. *ChaCha20 and Poly1305 for IETF Protocols*. RFC 8439, 2018. <https://www.rfc-editor.org/rfc/rfc8439.html>
21. Bitwarden. *Vault Timeout*. Consultado em 1 jan. 2027. <https://bitwarden.com/help/vault-timeout/>
22. libcrux. *ML-KEM*. Consultado em 1 jan. 2027. <https://github.com/celabshq/libcrux/tree/main/libcrux-ml-kem>
23. RustCrypto. *ml-kem*. Consultado em 1 jan. 2027. <https://github.com/RustCrypto/KEMs/tree/master/ml-kem>
24. RustCrypto. *x-wing*. Consultado em 1 jan. 2027. <https://github.com/RustCrypto/KEMs/tree/master/x-wing>
25. AWS. *aws-lc-rs*. Consultado em 1 jan. 2027. <https://github.com/aws/aws-lc-rs>
26. PQ Code Package. *mlkem-native*. Consultado em 1 jan. 2027. <https://github.com/pq-code-package/mlkem-native>
27. Valsorda, F. et al. *age*. Consultado em 1 jan. 2027. <https://github.com/FiloSottile/age>
28. Bernstein, D. J.; Bhargavan, K.; Bhasin, S. et al. *KyberSlash: Exploiting secret-dependent division timings in Kyber implementations. ePrint 2024/1049*. Consultado em 1 jan. 2027. <https://eprint.iacr.org/2024/1049>
29. RustSec. *RUSTSEC-2025-0144*. Consultado em 1 jan. 2027. <https://rustsec.org/advisories/RUSTSEC-2025-0144.html>
30. Schneider, M.; Lain, D.; Puddu, I. et al. *Breaking Bad: How Compilers Break Constant-Time Implementations*. arXiv:2410.13489, 2024. <https://arxiv.org/abs/2410.13489>
31. RustSec. *RUSTSEC-2026-0585*. Consultado em 1 jan. 2027. <https://rustsec.org/advisories/RUSTSEC-2026-0585.html>
32. RustSec. *RUSTSEC-2026-0331*. Consultado em 1 jan. 2027. <https://rustsec.org/advisories/RUSTSEC-2026-0331.html>
