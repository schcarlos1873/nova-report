---
name: nova-report-barcode-01-pesquisa-inventario
description: Pesquisar fontes oficiais e motores de barcode, confirmar cobertura e licenças por simbologia e inventariar os pontos de integração do Nova Report antes de especificar.
---

# Fase 1: Pesquisa e inventário

## Entradas
- `../../references/simbologias.md` (todas as colunas ❓ precisam ser resolvidas)
- `../../references/fontes-oficiais.md`
- Código: `crates/nova-domain`, `crates/nova-engine/src/render`, `apps/desktop/src/features`

## Tarefas
1. Confirmar no manual do Zint (chapter 6 / tabela `-b`) o suporte e a constante `BARCODE_*` de cada simbologia da lista. Se o site estiver fora, usar o `zint --help` de uma versão instalada ou o `docs/manual.txt` do repositório oficial.
2. Confirmar na BWIPP o nome do codificador e a norma de cada simbologia, abrindo a página de cada uma no wiki.
3. Resolver as lacunas: Standard 2 of 5 (é sinônimo de Industrial?), Code 93i (há especificação pública?), iQR (há licenciamento?), Tri-Optic e DUN-14 (perfis), circulares (transformação geométrica).
4. Comparar os runtimes WASM: plugin Typst nativo × `wasmtime` × `wasmi` (tamanho do binário, sandbox, desempenho, compatibilidade com typst 0.15 e Tauri 2). Medir; não supor.
5. Levantar licenças: Zint (BSD-3), BWIPP (MIT), fontes candidatas (OFL, comerciais).
6. Inventariar os pontos de integração e seus testes: `ElementKind`, validação, layout, transpiler, `FontLibrary`, comandos Tauri, toolbox, painel de propriedades, CLI.
7. Escolher o decodificador para os testes de ida e volta (ex.: `rxing`) e listar quais simbologias ele lê.

## Entregável
`docs/barcode/PESQUISA.md`: tabela final por simbologia (norma, motor, constante ou codificador, licença, decodificável nos testes?), recomendação de runtime com dados medidos, mapa de impacto no código, riscos e perguntas para o usuário.

## Não fazer
Não alterar código nem dependências. Não preencher células de cobertura de memória: marcar "não verificado".
