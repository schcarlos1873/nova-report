---
name: nova-report-barcode
description: Coordenar, por fases, a pesquisa, SRS, mockup, arquitetura de extensões plug-and-play (diretórios `extensions/` e `fonts/`), implementação, verificação e relatório de exemplo de códigos de barras 1D, circulares, 2D, empilhados e compostos no Nova Report. Usar ao planejar ou implementar qualquer recurso de barcode, extensão de simbologia ou fonte de relatório.
---

# Nova Report — Barcodes (skill coordenadora)

## Objetivo

Permitir que o Nova Report use **qualquer simbologia** de código de barras por meio de **extensões plug-and-play** (no modelo das extensões do VS Code): o usuário coloca um pacote em `extensions/` e uma fonte em `fonts/`, e o designer, o preview, a CLI e a exportação passam a reconhecê-los sem recompilar o produto.

## Regras desta skill

1. **Gate de validação:** nenhuma fase de implementação (4 a 9) começa antes de o SRS (fase 2) e o mockup (fase 3) serem **aprovados explicitamente pelo usuário**. Registrar a aprovação em `docs/barcode/DECISOES.md`.
2. Antes de cada fase, ler o `SKILL.md` e o `AGENT.md` da fase e a skill `../report-builder/SKILL.md` (princípios transversais, compatibilidade `.nrep`, paridade desktop/CLI).
3. Inspecionar o código real antes de propor mudanças. Pontos de integração já identificados:
   - `crates/nova-domain/src/report/element.rs`: `ElementKind` (Label, Expression, Image, Line, Rectangle, Table). O barcode entra como nova variante.
   - `crates/nova-domain/src/report/validation.rs`: validação do documento.
   - `crates/nova-engine/src/layout/processor.rs`, `render/model.rs`, `render/transpiler.rs`: pipeline até o Typst.
   - `crates/nova-engine/src/render/world.rs`: `FontLibrary` (fontes embutidas + sistema). As fontes de `fonts/` entram aqui.
   - `apps/desktop/src/features/{designer,properties,ribbon}`: canvas React-Konva, propriedades, Ribbon.
   - `crates/nova-cli`: paridade de renderização.
4. Citar a norma de cada simbologia (ver `references/simbologias.md`). Não inventar regras de codificação, dígitos verificadores ou dimensões: consultar a especificação ou a biblioteca de referência.
5. Não declarar como suportada uma simbologia sem um teste de ida e volta (codificar → decodificar) e um golden file.
6. Respeitar licenças: registrar a licença de cada motor, fonte e extensão. Fontes comerciais (ex.: IDAutomation) **não** são redistribuídas no repositório.

## Fases

| # | Fase | Skill / Agente | Entregável | Gate |
|---|---|---|---|---|
| 1 | Pesquisa e inventário | `phases/01-pesquisa-inventario/` | `docs/barcode/PESQUISA.md` (cobertura de motores, licenças, impactos no código) | — |
| 2 | SRS | `phases/02-srs/` | `docs/barcode/SRS.md` | Aprovação do usuário |
| 3 | Mockup de validação | `phases/03-mockup-validacao/` | `docs/barcode/mockup/` (HTML navegável) | **Aprovação do usuário** |
| 4 | Extensões e fontes | `phases/04-extensoes-fontes/` | `extensions/`, `fonts/`, manifesto, loader, registro, sandbox | Testes do loader |
| 5 | Domínio e engine | `phases/05-dominio-engine/` | `ElementKind::Barcode`, validação, render Typst, CLI | Golden files |
| 6 | Designer UI | `phases/06-designer-ui/` | Toolbox, Ribbon, propriedades, preview ao vivo | Revisão de UX |
| 7 | Catálogo de simbologias | `phases/07-catalogo-simbologias/` | Extensões por ondas (1D → 2D → empilhados/compostos → especiais/circulares) | Ida e volta por simbologia |
| 8 | Qualidade e verificação | `phases/08-qualidade-verificacao/` | Suíte de decodificação, matriz de conformidade, desempenho | Matriz verde |
| 10 | Fontes de barcode próprias | `phases/10-fontes-barcode-proprias/` | Fontes TTF/OTF geradas por script (Code 39, Code 128, EAN/UPC, ITF) + codificadores `font-encoder` + uso no XLSX | Ida e volta e paridade com o vetorial |
| 9 | Relatório de exemplo | `phases/09-relatorio-exemplo/` | `examples/etiqueta_barcodes.nrep` + PDF | Decodificação do PDF |

Ordem obrigatória: 1 → 2 → 3 (gate) → 4 → 5 → 6 → 7 → 10 → 8 → 9. As fases 6, 7 e 10 podem andar em paralelo depois de a fase 5 estabilizar o contrato. A fase 8 verifica também as fontes próprias, e a fase 9 as usa na exportação XLSX. A numeração 10 foi mantida para não renumerar as fases existentes.

## Referências desta skill

- `references/simbologias.md`: catálogo de simbologias pedido, normas oficiais e cobertura esperada dos motores.
- `references/arquitetura-extensoes.md`: proposta de arquitetura plug-and-play (manifesto, contratos, segurança). É proposta, não implementação.
- `references/fontes-oficiais.md`: links oficiais e o que cada um esclarece.
- `references/exemplo-etiqueta.webp`: etiqueta de referência para o relatório de exemplo (estilo AIAG B-10 com Data Identifiers ANSI MH10.8.2).

## Critério para encerrar cada fase

Entregar resumo do que foi feito, arquivos alterados, testes executados (com saída), limitações conhecidas, decisões pendentes e impacto em `.nrep`, engine, CLI e designer. Não apresentar item planejado como implementado.
