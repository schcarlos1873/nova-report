---
name: nova-report-barcode-03-mockup-validacao
description: Construir um mockup HTML navegável, fiel à UI atual do Nova Report, para o usuário validar o fluxo de barcodes, propriedades, painel de Extensões e fontes antes de qualquer implementação.
---

# Fase 3: Mockup de validação

## Entradas
SRS aprovado; screenshots em `docs/screenshots/` e `../../../report-builder/screen_*.png`; `../../references/exemplo-etiqueta.webp`.

## Entregável
`docs/barcode/mockup/index.html`, autocontido (pode usar bwip-js ou zint-wasm por CDN com versão fixa, só para desenhar símbolos reais no mockup), com:
1. Designer: Ribbon/toolbox com o grupo "Códigos de barras" (categorias Linear, 2D Matriz, Empilhado, Composto); arrastar para uma banda.
2. Painel de propriedades: simbologia, fonte de dados (campo, expressão ou fixo), módulo/X-dimension, altura, zona de silêncio, rotação, HRT, opções específicas (ECC do QR, tamanho do Data Matrix, colunas do PDF417, modo GS1), estado misto em seleção múltipla.
3. Validação ao vivo: dado inválido mostra erro inline e um placeholder no canvas.
4. Modo circular para um linear.
5. Painel de Extensões: lista, detalhes do manifesto, habilitar/desabilitar, erro de extensão inválida, licença.
6. Seletor de fontes mostrando as fontes vindas de `fonts/`.
7. Preview da etiqueta de exemplo (layout da `exemplo-etiqueta.webp`).

## Validação
- Roteiro de teste para o usuário (5 a 8 tarefas) e um registro de feedback em `docs/barcode/mockup/FEEDBACK.md`.
- Iterar até a aprovação. Registrar em `docs/barcode/DECISOES.md`. **Gate obrigatório antes da fase 4.**
