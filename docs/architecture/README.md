# Arquitetura

**Versão 0.1** · 1 de janeiro de 2027 · Proposta, ainda sem código

Gráfico editável: [`arquitetura.drawio`](arquitetura.drawio) · [abrir no draw.io](https://app.diagrams.net/#Uhttps%3A%2F%2Fraw.githubusercontent.com%2FVictor-Alves0%2FPersonal-AI-OS%2Fmain%2Fdocs%2Farchitecture%2Farquitetura.drawio)

## 1. Objetivo

Um programa que roda na máquina da pessoa e dá a todas as suas IAs a mesma memória, guardada com segurança e em mais de um lugar.

| Requisito | Significa |
|---|---|
| **Da pessoa** | Funciona sem conta, sem servidor de terceiros e sem internet |
| **Seguro** | Nada legível no disco nem nas cópias |
| **Leve** | Sem uso, não consome processador nem memória |
| **Durável** | Queda de energia não perde o que foi confirmado |
| **Portátil** | Linux, Windows e macOS primeiro; celular depois |
| **Sem dependências** | Só a biblioteca padrão do Rust, com uma decisão aberta sobre criptografia (seção 9) |

**Fora do objetivo:** executar modelos de IA de conversa, substituir um gerenciador de senhas ou servir várias pessoas no mesmo cofre.

## 2. Visão geral

![Visão geral](1-visao-geral.png)

Um único executável, com nome provisório `paios`, faz três papéis:

| Comando | Papel | Vive enquanto |
|---|---|---|
| `paios unlock` | Pede a senha e inicia o **núcleo** | O cofre estiver aberto |
| `paios mcp` | **Ponte** entre uma IA e o núcleo | A IA estiver aberta |
| `paios sync` e outros | Comando pontual | Terminar a tarefa |

A ponte é iniciada pelo próprio Claude Code ou Codex, que já sabem abrir um programa por comando. Não há serviço a instalar.

## 3. Segundo plano ou só quando chamado?

**Só quando chamado, com uma sessão.** O núcleo nasce quando a pessoa abre o cofre e termina sozinho.

![Liga e desliga](2-liga-e-desliga.png)

| Modo | Vantagem | Problema |
|---|---|---|
| Sempre em segundo plano | Resposta imediata | Consome sem uso; chaves expostas por mais tempo; exige instalar serviço em cada sistema |
| Um processo por chamada | Nada fica na memória | Pediria a senha **a cada chamada**, com segundos de espera |
| **Sessão sob demanda** | Uma senha por sessão, consumo zero quando fechado | É preciso abrir o cofre antes de usar |

Regras:

- **Cofre fechado e núcleo terminado são a mesma coisa.** Não existe núcleo "bloqueado" com chaves esquecidas.
- Fecha após 15 minutos sem uso, 8 horas no total ou por comando. Os tempos são ajustáveis.
- Ao fechar, termina a gravação em curso, sobrescreve as chaves e sai.
- Com o cofre fechado, a IA recebe um aviso claro. **A senha nunca passa pela IA.**
- Copiar e sincronizar não exigem o cofre aberto. O agendamento usa o agendador do próprio sistema.

Isto **revisa** o [estudo 003](../research/003-hermes.md), que sugeria um programa residente por HTTP. O centro único continua; deixa de ser permanente.

## 4. Como funciona

### Gravar

1. A IA chama `remember`. A ponte repassa ao núcleo com a identidade daquela IA.
2. O núcleo confere permissão, tamanho e formato.
3. O registro recebe identificador, origem e data, e é cifrado.
4. A linha é acrescentada ao arquivo e o sistema confirma que foi para o disco.
5. **Só então** a IA recebe a confirmação, e o índice é atualizado.

Repetir o mesmo pedido, com a mesma chave de repetição, não duplica a memória.

### Buscar

1. `search` filtra por permissão, projeto e validade, e só depois procura.
2. Devolve poucas linhas curtas com identificador e um nível de confiança, ou "não há memória sobre isso".
3. A IA escolhe e pede o texto com `read`.

### Operações

| Operação | Faz |
|---|---|
| `remember` | Grava uma memória nova, ou uma que substitui outra |
| `search` | Encontra |
| `read` | Lê uma ou várias pelo identificador |
| `query` | Filtra, conta e soma dados |
| `forget` | Apaga |

## 5. O cofre no disco

```text
cofre/
├── vault.json              versão, parâmetros da senha e chave do cofre protegida
└── log/
    ├── <aparelho-a>/
    │   ├── 000001.jsonl    completo, não muda mais
    │   └── 000002.jsonl    em uso
    └── <aparelho-b>/
        └── 000001.jsonl
```

- **Uma linha, um registro.** Cada linha é um JSON com número de sequência, dados da cifra e conteúdo cifrado. Uma linha estragada não invalida as outras.
- **Cada aparelho só escreve nos seus arquivos.** Juntar dois aparelhos é juntar arquivos, sem dois deles disputando o mesmo.
- **Linhas encadeadas.** Cada uma confirma a anterior, o que revela alteração, troca de ordem ou falta no meio.
- **Última linha incompleta**, por queda de energia, é detectada e descartada ao abrir. Ela nunca tinha sido confirmada.
- **Índices não vão para o disco.** São refeitos ao abrir. Isso evita guardar texto legível e elimina índice desatualizado. Revisar se abrir ficar lento.
- **Um só gravador.** Uma trava de arquivo impede dois núcleos no mesmo cofre.
- `vault.json` é **indispensável**: sem ele, nem a senha certa abre o cofre. Toda cópia o inclui.

**Edição simultânea.** Se dois aparelhos mudarem a mesma memória sem conexão, as duas versões ficam guardadas e o conflito é mostrado. Nada é descartado em silêncio.

**Apagar de verdade.** `forget` esconde na hora e, na limpeza, o arquivo é reescrito sem a memória. Cópias antigas ainda a contêm até serem substituídas; o programa precisa dizer isso.

## 6. Componentes

```mermaid
flowchart LR
  APP["paios<br/>comandos, MCP, HTTP"] --> CORE["core<br/>memória, regras, busca"]
  APP --> VAULT["vault<br/>formato e gravação"]
  APP --> PLAT["platform<br/>disco, relógio, aleatoriedade, senha"]
  VAULT --> CORE
  VAULT --> CRYPTO["crypto<br/>cifra, senha, chaves"]
  PLAT --> CORE
```

| Parte | Responsabilidade | Não pode |
|---|---|---|
| `core` | O que é uma memória, permissões, busca | Acessar disco, rede ou relógio diretamente |
| `crypto` | Cifrar e derivar chaves | Conhecer memórias |
| `vault` | Ler, gravar e conferir o formato | Conhecer MCP ou HTTP |
| `platform` | O que muda entre sistemas | Conter regra do projeto |
| `paios` | Juntar tudo e falar com o mundo | Conter regra do projeto |

O `core` define as interfaces de que precisa, e as outras partes as cumprem. Por isso ele pode ser testado sem disco e reaproveitado no celular.

**Comunicação entre ponte e núcleo.** Linux e macOS: *socket* local em pasta só da pessoa. Windows: conexão em `127.0.0.1`, porque o *socket* local do Rust ainda é experimental ali. Nos dois casos, com credencial.

## 7. Segurança

| Situação | Protege? | Como |
|---|:-:|---|
| Computador ou pen drive roubado, cofre fechado | Sim | Tudo cifrado; depende de **senha forte** |
| Nuvem invadida ou curiosa | Sim | Só recebe arquivos cifrados |
| Cópia alterada por terceiros | Detecta | Cifra autenticada e linhas encadeadas |
| Cópia trocada por uma versão antiga | Em parte | Comparação com o último estado visto em cada aparelho |
| Página da internet tentando acessar a porta local | Sim | Só `127.0.0.1`, origem conferida e credencial |
| IA lendo além do devido | Limita | Credencial e permissões por IA |
| Memória com instrução maliciosa | Limita | Conteúdo entregue como dado, com origem visível |
| Programa malicioso na mesma conta, cofre aberto | **Não** | Pode ler a memória do processo ou a tela |
| Senha esquecida, sem chave de recuperação | **Não** | Não há porta dos fundos |
| Provedor da IA | **Não** | O que a IA lê é enviado a quem a fornece |

O último ponto merece destaque: **o cofre é local, mas a resposta a uma busca segue para a empresa daquela IA.** Por isso as permissões por IA fazem parte do núcleo desde o início, e memórias poderão ser marcadas como "nunca entregar a IA externa".

Os arquivos cifrados ainda revelam tamanho, quantidade de registros, número de aparelhos e datas.

**Chaves.** A senha protege uma chave de cofre aleatória; ela cifra os dados. Trocar a senha não recifra tudo. Quem tiver uma cópia antiga e a senha antiga ainda a abre; se a senha vazou, troca-se também a chave do cofre. Detalhes no [estudo 004](../research/004-harpocrates.md).

## 8. Por que assim

| Nº | Decisão | Alternativa recusada | Motivo | Rever se |
|---|---|---|---|---|
| D1 | Sessão sob demanda | Serviço permanente | Consumo zero e menos exposição | Surgir acesso remoto |
| D2 | Um núcleo para todas as IAs | Um por IA | Uma senha, um gravador | Não previsto |
| D3 | Ponte MCP por comando; HTTP opcional | Só HTTP | Nada a configurar; menos portas abertas | Um cliente só aceitar HTTP |
| D4 | Registro só de acréscimo, em linhas | Banco SQL | Recuperável, simples, sem dependência | Passar de centenas de milhares de registros |
| D5 | Arquivo por aparelho | Arquivo único | Sincronia sem disputa | Não previsto |
| D6 | Índice só na memória | Índice no disco | Mais seguro e sem dessincronia | Abrir levar mais de 3 segundos |
| D7 | Cópia por pastas | Integração com cada nuvem | Serve a qualquer nuvem, disco ou servidor; dispensa TLS próprio | A pessoa não tiver como sincronizar pastas |
| D8 | Caminho da senha só simétrico | Híbrido em tudo | Já resiste ao ataque quântico conhecido | Houver chave pública: aí, sempre híbrido |
| D9 | Extensões como programas separados | Código carregado no núcleo | Extensão com defeito não alcança as chaves | Não previsto |

## 9. Decisões em aberto

| Nº | Questão | Recomendação |
|---|---|---|
| A1 | Criptografia e "zero dependências" | Copiar código verificado para o repositório; não escrever o nosso |
| A2 | Licença do projeto | Apache-2.0 ou MIT, antes de receber contribuições |
| A3 | Nome do comando | `paios`, provisório |
| A4 | Chave de recuperação impressa | Oferecer ao criar o cofre, opcional |
| A5 | Idioma da documentação | Inglês, por ser aberto a todos |

A1 precisa ser resolvida antes da etapa 2; A2, antes de copiar código de terceiros.

## 10. Expansões

Cada uma entra por um ponto já previsto, sem mudar o formato do cofre.

| Expansão | Entra por | Exige |
|---|---|---|
| Nova IA ou programa | MCP ou HTTP | Uma credencial |
| Novo destino de cópia | Comando de cópia | Uma pasta |
| Busca por significado | Novo índice no `core` | Modelo local opcional |
| Gravar com o cofre fechado | Caixa de entrada | Chave pública híbrida |
| Anexos | Pasta nova no cofre | Cifra em blocos |
| Tela própria | HTTP local | Nada no núcleo |
| Celular | `core`, `vault` e `crypto` como biblioteca | `platform` novo |
| Acesso de fora de casa | Túnel da pessoa, como VPN ou SSH | Rever D1 |

## 11. Etapas

![Acompanhamento](3-acompanhamento.png)

| Etapa | Pronta quando |
|---|---|
| **1. Fundação** | Compila e testa em Linux, Windows e macOS; formato do cofre documentado |
| **2. Cofre** | Interromper a gravação em qualquer ponto nunca perde um registro confirmado |
| **3. Memória** | As cinco operações funcionam pelo terminal |
| **4. IAs** | Claude Code e Codex leem e gravam a mesma memória |
| **5. Cópias e sincronia** | Cofre restaurado em outro computador, a partir de cada destino |
| **6. Busca por significado** | Melhora medida sobre a busca por palavras |
| **7. Aplicativos** | A definir |

### Metas a medir

- **H19.** Abrir um cofre de 50 mil notas leva menos de 3 segundos, com Argon2id incluído.
- **H20.** O núcleo aberto com 50 mil notas usa menos de 300 MB de memória.
- **H21.** Gravar uma nota, com confirmação do disco, leva menos de 50 ms no percentil 95.

São metas nossas, ainda sem medição.
