# NovaReport Builder — instruções para o Claude Code

Arquitetura: `docs/ARCHITECTURE.md`. Uso e comandos: `README.md`.

## Time de agentes

Este repositório tem um time de agentes em `.claude/agents/`, coordenado por um orquestrador.

- **Orquestrador**: `nova-orchestrator`. Inicie com `claude --agent nova-orchestrator`. Numa sessão
  comum, a sessão principal faz esse papel e segue as mesmas regras.
- **Especialistas**: `nova-domain` (.nrep e casos de uso), `nova-engine` (Polars, Rhai, layout,
  Typst, exportação), `nova-connectors` (drivers, cofre, CLI), `nova-frontend` (React/Konva,
  IPC Tauri, i18n), `nova-qa` (testes e desempenho), `nova-reviewer` (revisão somente leitura),
  `nova-docs` (README, arquitetura e manual).
- **Comunicação**: `.claude/team/PROTOCOL.md` (ciclo, briefing, relatório),
  `.claude/team/CONTRACTS.md` (donos, contratos entre camadas, matriz de roteamento) e um arquivo
  por tarefa em `.claude/team/tasks/` (copie `_TEMPLATE.md`).

Para mudanças que atravessam camadas, siga a matriz de `CONTRACTS.md`: contrato do `.nrep` primeiro
(`nova-domain`), depois engine e frontend, depois QA, revisão e documentação.

## Regras gerais

- Não fazer commit nem push sem pedido explícito.
- O repositório costuma ter trabalho em andamento não commitado: confira `git status` antes de editar.
- Senhas e dados pessoais nunca entram em `.nrep`, exemplos, testes ou logs.
- Respostas em pt-BR, com nível de confiança [Certo], [Provável] ou [Palpite] nas conclusões relevantes.
