# Documentação

O projeto se organiza em quatro áreas. Segurança atravessa todas.

| Área | Responde | Inclui | Situação |
|---|---|---|---|
| [**Arquitetura**](architecture/README.md) | Como funciona e por quê? | Funcionamento, porquê, segurança, expansões | Versão 0.1 |
| **Custos** | Quanto consome e quanto custa? | Computação, ferramentas, hospedagem própria | A fazer |
| **Manutenção** | Como continua funcionando e seguro? | Atualizações, correções, troca de chaves e de algoritmos | A fazer |
| **Sincronia** | Como não perder e usar em todo lugar? | Plataformas, diversificação, cópias, **restauração** | A fazer |

Ajustes sobre a ideia inicial:

- **Criptografia** foi dividida: o desenho fica na Arquitetura, porque muda o formato dos arquivos; a troca de chaves e algoritmos fica na Manutenção.
- **Restauração** entrou na Sincronia: uma cópia só conta depois que se prova que ela abre.
- **Diversificação** parte da regra 3-2-1: três cópias, em dois tipos de lugar, uma fora de casa.

Os estudos que embasam as decisões estão em [`research`](research/README.md).
