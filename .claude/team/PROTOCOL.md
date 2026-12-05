# Protocolo de comunicação do time NovaReport

Este documento define como o orquestrador e os subagentes trocam contexto. Todos os agentes
devem lê-lo antes de começar uma tarefa.

## Restrição de plataforma (por que o protocolo existe)

- No Claude Code, **subagentes não criam outros subagentes**. Só o agente principal (a sessão
  principal ou `claude --agent nova-orchestrator`) usa a ferramenta `Agent`.
- Um subagente **começa sem memória da conversa**. Ele só sabe o que estiver no briefing e nos
  arquivos que ler.
- O orquestrador **só vê o relatório final** do subagente, não o trabalho intermediário.

Por isso o contexto é compartilhado por **três canais**, nesta ordem de preferência:

| Canal | Uso | Vida útil |
| :--- | :--- | :--- |
| **Arquivo de tarefa** `.claude/team/tasks/<id>.md` | Fonte única da tarefa: objetivo, decisões, contratos, status de cada agente, pendências | Durante a tarefa (não versionado) |
| **Briefing** (prompt do `Agent`) + **SendMessage** | Instrução pontual; continuar um agente que já tem o contexto carregado | Uma execução |
| **Documentos do repositório** (`docs/ARCHITECTURE.md`, `CONTRACTS.md`, skills) | Decisões duráveis e contratos entre camadas | Permanente (versionado) |

## Ciclo de uma tarefa

1. **Triagem (orquestrador)**: classifica a solicitação, identifica as camadas afetadas pela
   matriz de `CONTRACTS.md` e decide se a tarefa é simples (faz direto) ou exige time.
2. **Abertura**: copia `tasks/_TEMPLATE.md` para `tasks/<AAAA-MM-DD>-<slug>.md` e preenche
   objetivo, escopo, critérios de aceite e o contrato entre camadas (ex.: novo campo do `.nrep`).
3. **Contrato primeiro**: quando a mudança atravessa camadas, `nova-domain` define o contrato
   (`.nrep`/serde/validação) **antes** de engine e frontend começarem. Os demais leem o contrato no
   arquivo de tarefa; ninguém inventa o formato por conta própria.
4. **Execução**: o orquestrador delega com briefing no formato abaixo. Agentes com conjuntos de
   arquivos **disjuntos** podem rodar em paralelo; quem toca o mesmo arquivo roda em sequência.
5. **Verificação**: `nova-qa` executa testes; `nova-reviewer` revisa o diff sem receber a
   conclusão dos implementadores (leitura independente).
6. **Documentação**: `nova-docs` atualiza README, ARCHITECTURE e manual de treinamento quando o
   comportamento visível mudar.
7. **Fechamento**: o orquestrador consolida o relatório ao usuário, move decisões duráveis para
   `docs/ARCHITECTURE.md` e marca a tarefa como `concluída`.

## Formato do briefing (orquestrador → subagente)

```
Tarefa: .claude/team/tasks/<arquivo>.md   (leia antes de tudo)
Objetivo: <uma frase>
Seu escopo: <arquivos/módulos que você pode alterar>
Fora do escopo: <o que não tocar>
Contrato a respeitar: <seção do arquivo de tarefa ou CONTRACTS.md>
Já descartado: <hipóteses/abordagens que não servem>
Critério de pronto: <testes/comandos que devem passar>
```

## Formato do relatório (subagente → orquestrador)

Todo subagente termina com este bloco e **também o registra** na sua seção do arquivo de tarefa:

```
## Relatório — <agente>
Status: concluído | parcial | bloqueado
Alterações: <arquivo:linha — o que mudou>
Verificação: <comandos executados e resultado real; falhas com a saída>
Decisões tomadas: <decisão — motivo — [Certo|Provável|Palpite]>
Impacto em outras camadas: <quem precisa agir e o quê>
Pendências/riscos: <lista>
```

## Regras de convivência

- **Não commitar** nem fazer push. Commit é decisão do usuário, via orquestrador.
- **Não alterar o contrato** definido por outro agente. Se ele estiver errado, registre em
  "Bloqueios" no arquivo de tarefa e devolva ao orquestrador.
- **Não apagar trabalho alheio** não commitado (o repositório tem mudanças em andamento; confira
  `git status` antes de editar).
- **Relatar com fidelidade**: teste não executado é "não verificado", nunca "ok".
- Senhas, strings de conexão reais e dados pessoais **nunca** entram em arquivos de tarefa,
  exemplos ou logs (LGPD e cofre do SO).
- Marque conclusões relevantes com [Certo], [Provável] ou [Palpite].
