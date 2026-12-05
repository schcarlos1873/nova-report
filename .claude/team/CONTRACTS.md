# Contratos entre camadas e matriz de roteamento

Referência do orquestrador para decidir **quem** atua e **em que ordem**. Mantenha este arquivo
atualizado quando surgir um novo ponto de integração.

## Donos por área

| Agente | Dono de | Não toca |
| :--- | :--- | :--- |
| `nova-domain` | `crates/nova-domain`, `crates/nova-application`, formato `.nrep` | UI, Typst, drivers |
| `nova-engine` | `crates/nova-engine` (data, expression, layout, render, export), `crates/nova-extensions` | drivers, UI |
| `nova-connectors` | `crates/nova-connectors`, `proto/`, `crates/nova-cli` | layout, UI |
| `nova-frontend` | `apps/desktop/src`, `apps/desktop/src-tauri` (comandos IPC) | regras de domínio duplicadas na UI |
| `nova-qa` | testes (`**/tests.rs`, `apps/desktop/src/__tests__`), `examples/`, medições de desempenho | código de produção (só reporta) |
| `nova-reviewer` | revisão somente leitura | qualquer escrita |
| `nova-docs` | `README.md`, `docs/`, `docs/treinamento/`, `THIRD_PARTY.md` | código |

## Contratos que atravessam camadas

1. **Formato `.nrep`** — `crates/nova-domain/src/report/*` (serde, `to_canonical_json`,
   `validate()`) ↔ `apps/desktop/src/domain/types.ts` + `factory.ts`. Toda mudança é
   **retrocompatível** (campos novos com `#[serde(default)]`/opcionais) ou exige migração explícita.
2. **IPC Tauri** — `apps/desktop/src-tauri/src/commands.rs` ↔ `apps/desktop/src/infra/api.ts`
   (único ponto do frontend que conhece comandos) ↔ `infra/devMock.ts` (mock do modo `?demo`).
3. **Modelo renderizado** — `nova-engine/src/render/model.rs` (mm) ↔ `transpiler.rs` (Typst).
   Texto de dados/usuário **sempre** como literal de string Typst escapada; cores validadas.
4. **Port `DataProvider` / `ConnectorGateway`** — engine/application ↔ `nova-connectors`.
5. **Geometria** — 1 mm na tela = 1 mm no PDF (`domain/geometry.ts`, DPI 96). A UI não recalcula
   regras de layout do engine.
6. **i18n** — toda string visível existe em `pt-BR.ts`, `en-US.ts` e `es-ES.ts`
   (`__tests__/i18n.test.ts` verifica).

## Matriz de roteamento (ordem de execução)

| Tipo de solicitação | Sequência |
| :--- | :--- |
| Novo tipo de elemento (ex.: chart, barcode, matrix) | domain → (engine ∥ frontend) → qa → reviewer → docs |
| Nova propriedade de elemento/banda | domain → (engine ∥ frontend) → qa → docs |
| Função nova em expressões (Rhai) | engine → frontend (editor ƒx/lista de funções) → qa → docs |
| Novo driver / dialeto / introspecção | connectors → (frontend se o formulário mudar) → qa → reviewer |
| Ajuste só visual no designer | frontend → qa |
| Bug de render/PDF/paginação | engine → qa |
| Bug de validação do `.nrep` | domain → qa |
| Desempenho | qa (medir) → dono da área (corrigir) → qa (medir de novo) |
| Segurança / auditoria | reviewer → donos das áreas apontadas → qa |
| Documentação / manual | docs |
| Pergunta ou análise sem alteração | orquestrador responde direto (ou `Explore`) |

`∥` = pode rodar em paralelo, desde que os arquivos sejam disjuntos e o contrato já esteja no
arquivo de tarefa.

## Comandos de verificação

```bash
cargo test --workspace
cargo test -p <crate>
cargo test -p nova-engine --release -- --ignored --nocapture perf_     # desempenho
cargo run --release -p nova-cli -- validate examples/<arquivo>.nrep
cargo run --release -p nova-cli -- render examples/<arquivo>.nrep -o /tmp/saida.pdf
cd apps/desktop && npm run typecheck && npm test
```

Metas da Fase 1: preview < 50 ms até 50 páginas com cache quente; memória < 150 MB.
