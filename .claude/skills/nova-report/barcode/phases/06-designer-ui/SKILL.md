---
name: nova-report-barcode-06-designer-ui
description: Implementar no desktop (React/Konva/Zustand) a toolbox dinâmica de barcodes, as propriedades geradas a partir do inputSchema, o preview ao vivo no canvas, o painel de Extensões e o seletor de fontes, conforme o mockup aprovado.
---

# Fase 6: Designer UI

## Escopo
- Toolbox e Ribbon: grupo "Códigos de barras", populado por `list_extensions` (categoria, ícone, label).
- Canvas: o elemento Barcode renderiza o SVG devolvido pela engine (comando Tauri) com debounce; placeholder com erro quando inválido.
- Propriedades: seção comum (posição, tamanho, rotação, cores, HRT) e seção específica gerada a partir do `inputSchema` (tipos, enums, min/max, ajuda). Seleção múltipla com estado misto, conforme a skill report-builder.
- Vínculo de dados: campo, expressão ou parâmetro, reaproveitando o editor de expressões existente.
- Painel de Extensões e seletor de fontes com as fontes de `fonts/`.
- Atalhos, foco, rótulos acessíveis, textos em pt-BR.

## Testes
Unitários dos componentes e do gerador de formulário; fluxo e2e (inserir, configurar, preview, exportar); comparação visual com o mockup aprovado.
