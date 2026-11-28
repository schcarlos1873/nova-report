# Mockup de barcodes: roteiro e registro de feedback (fase 3)

**Como abrir:** abra `docs/barcode/mockup/index.html` no navegador. Ele precisa de internet para carregar o bwip-js 4.11.4 (MIT) pelo jsDelivr, que só desenha símbolos reais no mockup. O app real usará a extensão Zint embutida e funcionará offline.

**Atalhos de revisão (URL):** `#preview` (etiqueta de exemplo), `#extensoes` (painel com a extensão inválida), `#galeria`, `#multi` (seleção múltipla), `#erro` (validação ao vivo).

O mockup segue o tema do sistema (claro ou escuro), com as mesmas cores do `styles.css` do app.

## Cobertura dos 7 fluxos da fase 3

| # | Fluxo | Onde ver |
|---|---|---|
| 1 | Ribbon/toolbox com "Códigos de barras" por categoria; arrastar para a banda | Inserir → Códigos de barras (Code 128, QR, Data Matrix, **Mais ▼**) |
| 2 | Propriedades: simbologia, dados, X, altura, zona de silêncio, rotação, HRT, opções específicas, estado misto | Painel direito; ⇧+clique em dois barcodes |
| 3 | Validação ao vivo: erro inline + placeholder | EAN-13 com `12A4` (`#erro`) |
| 4 | Modo circular | Code 93 da área de testes (Layout → Circular, selo "Experimental") |
| 5 | Painel de Extensões: lista, manifesto, ativar/desativar, erro, licença | Ribbon "Extensões" ou barra de status (`#extensoes`) |
| 6 | Seletor de fontes com `fonts/` | HRT → Fonte (grupos Embutidas, Sistema, Projeto `./fonts`, Extensões) |
| 7 | Preview da etiqueta de exemplo | Botão **Pré-visualizar** (`#preview`) |

## Roteiro de teste (8 tarefas)

Marque ✅ (ok), ⚠ (funciona, mas estranhei) ou ❌ (não entendi ou faltou algo) e comente.

| # | Tarefa | Resultado | Comentário |
|---|---|---|---|
| 1 | Inserir um Code 128 pelo Ribbon, arrastando para a área de testes | | |
| 2 | Abrir **Mais ▼**, buscar "Matrix 2 of 5" (deve achar "Standard 2 of 5") e inserir um QR Code | | |
| 3 | Mudar a ECC do QR para H e vinculá-lo ao campo `part_no` arrastando da árvore (selo "amostra") | | |
| 4 | Trocar um barcode para EAN-13 com `12A4`: erro inline e placeholder; corrigir para `789123456789` | | |
| 5 | No circular, mudar o raio interno para 3 mm (erro de módulo mínimo) e voltar para 7 mm | | |
| 6 | Selecionar dois barcodes (⇧+clique), conferir o estado misto e girar os dois para 90° | | |
| 7 | Ativar o HRT e trocar a fonte; conferir a origem `./fonts` e as fontes de extensão | | |
| 8 | Abrir Extensões, ver o erro de integridade, desativar o Zint (placeholders), reativar e pré-visualizar | | |

## Perguntas de UX para responder

1. O lugar do grupo "Códigos de barras" (aba Inserir do Ribbon, com 3 atalhos + galeria) está bom, ou prefere tudo só na galeria?
2. O selo **"amostra"** no canvas (valor vindo de campo) ajuda ou polui?
3. O painel de Extensões como **janela modal** está bom, ou prefere uma aba fixa no painel esquerdo?
4. "Por módulo (X)" como modo de tamanho padrão está bom para quem desenha etiquetas?

## Limitações do mockup (não são requisitos)

- Os símbolos vêm do bwip-js (BWIPP), não do Zint. Pode haver pequenas diferenças de desenho entre os dois motores.
- O avaliador de expressões só entende `"texto" + Fields.x + Params.x` e um `Barcode.Iso15434` simplificado.
- Não há redimensionamento por alça, desfazer nem salvar. A rotação é só visual.
- Apenas o Zint, as fontes Nova, o Postal (ACME) e o iQR existem no painel de Extensões, e só como dados fictícios. Não há instalação real.

## Registro de feedback

| Data | Quem | Tarefa ou tela | Feedback | Ação |
|---|---|---|---|---|
| | | | | |
