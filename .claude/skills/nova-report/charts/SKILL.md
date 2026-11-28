---
name: nova-report-charts
description: Use this skill whenever implementing, designing, reviewing, or debugging charts and data visualizations in NovaReport, including chart elements, series/category groups, aggregation, axes, legends, conditional formatting, preview, PDF/XLSX export, or migration from SSRS charts. Inspect existing .nrep, engine, rendering, and designer contracts before changing them.
---

# NovaReport Charts

## Objetivo

Orientar a implementação de gráficos como regiões de dados editáveis do NovaReport. O gráfico deve ser definido no relatório, calculado de forma previsível no engine e renderizado com comportamento coerente entre preview, PDF e demais saídas aplicáveis. Não tratar as possibilidades desta skill como funcionalidades já implementadas.

## Referência funcional

Use [Microsoft Learn: Charts in a paginated report](https://learn.microsoft.com/en-us/sql/reporting-services/report-design/charts-report-builder-and-ssrs?view=sql-server-ver16) como referência conceitual:

- Áreas de dados equivalentes a categorias, séries e valores; categorias/séries podem ser agrupadas e aninhadas.
- Valores são agregados por grupo; a série dinâmica depende dos valores únicos do campo de série.
- O gráfico é vinculado a um dataset; para combinar fontes, os dados precisam ser relacionados antes ou por uma estratégia explícita no produto.
- Tipos diferentes comunicam dados diferentes; volume, dados nulos, categorias e rótulos afetam legibilidade.
- Legenda, eixos, rótulos, áreas do gráfico, múltiplas séries e agregações são dimensões de configuração.

Use a referência para comportamento, não para reproduzir fielmente limitações ou a interface do SSRS. Report Parts são obsoletos no SSRS e não devem ser tratados como requisito.

## Contexto NovaReport

Antes de implementar, confirme no repositório:

- `.claude/skills/nova-report/report-builder/SKILL.md`, `docs/ARCHITECTURE.md` e a arquitetura por camadas.
- Contrato do domínio `.nrep`, serialização/canonicalização, validação e compatibilidade.
- `crates/nova-engine`: `ReportProcessor`, `RenderedElement`, `TypstTranspiler`, expressões Rhai e exportadores.
- `apps/desktop/src`: tipos/fábricas, store, designer Konva, propriedades e preview.
- Testes, exemplos e dependências já instaladas.

A arquitetura documenta que gráficos ainda não existem como elementos. A implementação deve atravessar domínio, engine e desktop; gerar SVG apenas no frontend não atende à CLI nem à renderização de PDF.

## Fluxo de trabalho

1. **Inventarie e localize os contratos.** Identifique todos os pontos que precisam reconhecer um novo tipo: domínio, serde, fábrica, validação, comandos/histórico, seleção, propriedades, dados, render model, transpiler, preview, exportação e testes.
2. **Proponha escopo e critérios.** Separe MVP de extensões, registre formatos de saída suportados, riscos e compatibilidade `.nrep`. Evite grandes mudanças de dependências sem confirmar manutenção, licença, tamanho, suporte WASM/native e integração com Typst.
3. **Defina um modelo declarativo.** Mantenha dados, mapeamento de campos, grupos, agregadores, eixos, séries, rótulos e estilo separados dos valores calculados. Use contratos tipados e validáveis, sem scripts de usuário executados fora do sandbox.
4. **Implemente sem duplicar responsabilidades.** Agrupe e agregue dados no engine, produza uma representação intermediária de renderização e deixe a UI configurar/projetar o elemento. Preserve segurança de texto, cores e expressões.
5. **Valide todos os caminhos.** Teste grupos/ordem/agregações, dados vazios e nulos, limites de cardinalidade, responsividade no layout, round-trip `.nrep`, preview e PDF. Verifique separadamente CSV/XLSX; não prometa que preservam a visualização se a arquitetura atual só exporta dados.
6. **Entregue com transparência.** Informe arquivos, contratos, decisões, testes executados, formatos suportados, lacunas e próximos passos.

## MVP recomendado

Comece com uma fatia funcional pequena, mas vertical:

- Tipos **coluna/barra**, **linha** e **área**; avaliar barra horizontal como orientação, não como tipo de dado separado.
- Um dataset por gráfico; campos para categoria, uma ou mais séries e valor numérico.
- Agregações explícitas, escolhidas dentre as funções já suportadas pelo engine. Não assumir `SUM` em todo caso: permitir decisão explícita e apresentar a agregação corrente.
- Uma série estática ou agrupamento dinâmico por campo, com ordenação estável e limite de categorias/séries.
- Título, legenda opcional, rótulos de eixos, cores de série, rótulos de dados opcionais e dimensões do elemento.
- Tratamento definido para `NULL`, categorias ausentes e dataset vazio; nunca converter silenciosamente erro de tipo ou número inválido em zero.
- Renderização determinística no pipeline nativo e preview que represente a mesma definição usada pelo PDF.

Pizza/rosca, dispersão, bolhas, histograma, box plot, mapa de calor e combinação de tipos são extensões. Inclua cada um somente quando os dados e casos de uso justificarem; a skill deve recomendar o gráfico apropriado em vez de oferecer todos sem critério.

## Semântica e qualidade dos dados

- O gráfico resume dados: filtre, agrupe e agregue antes da renderização quando possível; não desenhe um ponto por linha sem necessidade.
- Campo de valor textual não deve ser convertido implicitamente para número. Apresente erro/aviso com nome do campo e tipo esperado.
- Defina se categorias nulas são omitidas ou apresentadas como “(sem valor)”; para séries esparsas, escolha de forma explícita entre lacuna, zero ou ausência de ponto.
- Garanta ordem determinística: respeite ordem de consulta quando contratada ou use ordenação configurável; não dependa da ordem incidental de mapa/hash.
- Reduza poluição visual: limite de categorias e séries, omissão/rotação inteligente de rótulos e aviso para pizza com muitas fatias.
- Para gráficos temporais, trate ordenação cronológica e intervalos ausentes como semântica própria; não ordenar datas lexicalmente.
- Não truncar conjuntos grandes silenciosamente. Defina limite, agregação, amostragem ou mensagem clara, com impacto conhecido na interpretação.

## Layout e renderização

- Respeite dimensões em mm, área útil da página, margens e posicionamento do elemento.
- Use uma representação intermediária independente da UI; evite acoplar layout/exportação a componentes React.
- Escolha estratégia compatível com o pipeline atual (Typst/SVG ou outra após análise). Conteúdo textual deve ser escapado; cores e dimensões validadas.
- Defina comportamento para gráfico maior que a área disponível, quebra entre páginas e repetição. Não reduza fonte/rótulos de forma imprevisível.
- PDF/preview são alvos visuais primários. Para XLSX, avaliar gráficos nativos apenas se a arquitetura e bibliotecas de exportação permitirem; não simular suporte com imagem sem informar limitações. CSV é tabular, não visual.
- Mantenha renderização reproduzível entre plataforma desktop e CLI.

## Propriedades que podem ser necessárias

Considere, priorizando UX e sem expor uma parede de controles:

- **Dados:** dataset, campo de categoria, campo de série, campo de valor, agregador, ordenação e filtro.
- **Visual:** tipo/orientação, título, paleta, cor por série, grade, fundo/borda, legenda e posição.
- **Eixos:** título, formato numérico/data, mínimo/máximo, início em zero quando pertinente, escala linear/logarítmica com validações e marcas/grade.
- **Rótulos:** habilitar, formato, precisão, rotação/ocultação inteligente e regra de colisão.
- **Séries:** agrupamento empilhado/agrupado, estilo de linha/marcador e eixo secundário apenas se houver justificativa e escala explícita.
- **Interação futura:** seleção/drillthrough, tooltip rico e filtros vinculados a parâmetros. O relatório paginado continua útil sem interação.

Não implemente cada propriedade no MVP. Eixos secundários, escalas logarítmicas, múltiplas áreas/eixos e combinação de tipos podem tornar a leitura enganosa; validar unidades, escalas e apresentação antes de oferecer.

## Melhorias além do SSRS

Sugira opções com custo e risco, escolhendo as que resolvem problemas reais:

- **Prévia de dados real**, quando disponível, mais uma amostra sintética claramente sinalizada quando ainda não há execução do dataset.
- **Assistente de escolha do gráfico** baseado em tipo de dado, número de categorias/séries e objetivo analítico.
- **Alertas de interpretação**: eixo truncado, muitas fatias, série com escalas incompatíveis, unidade divergente, excesso de categorias/rótulos e agregação implícita.
- **Paletas acessíveis** para daltonismo, contraste suficiente, padrões além de cor e texto alternativo/descrição acessível.
- **Formatação condicional e anotações** para limites, metas, faixas de tolerância e pontos fora de controle.
- **Drillthrough tipado e seguro** para linhas subjacentes, com parâmetros mapeados, em vez de navegação opaca baseada em nomes de relatórios.
- **Interação no preview** (tooltip, zoom/filtro e seleção) como camada opcional, mantendo PDF estático determinístico.
- **Séries temporais** com agregação por janela, lacunas explícitas e linha de tendência/média móvel; documentar método e efeitos.
- **Exportação com escolha explícita** entre imagem fiel e gráfico nativo editável em XLSX, caso tecnicamente suportado.
- **Telemetria local/profiling de renderização** opt-in e sem envio de dados, para detectar custo em datasets grandes.

## Testes e critérios de aceite

- Definição de gráfico salva/carrega em `.nrep` sem quebrar relatórios legados.
- Campos, tipos e agregadores inválidos produzem erro/aviso acionável.
- Dados sintéticos conhecidos verificam corretamente agregações, séries, ordenação e valores ausentes.
- Dataset vazio, valores nulos, categoria única, muitas categorias/séries e valores negativos têm comportamento testado.
- Mesmo conjunto de dados e configuração produz estrutura/renderização estável no preview e PDF.
- Layout respeita dimensões e página; texto, cores e expressões seguem os limites de segurança já existentes.
- CSV/XLSX têm comportamento e limitações verificados, não presumidos.
- Executar testes Rust e frontend pertinentes; reportar falhas preexistentes separadamente.

## Entrega

Responda em português brasileiro. Apresente o inventário da arquitetura, proposta de MVP, opções além do SSRS com trade-offs, critérios de aceite e decisões abertas. Em implementação, liste mudanças, comandos de teste e limitações. Diferencie claramente o que existe do que é apenas recomendado.
