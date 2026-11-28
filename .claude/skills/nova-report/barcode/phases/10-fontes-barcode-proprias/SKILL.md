---
name: nova-report-barcode-10-fontes-barcode-proprias
description: Desenvolver fontes de barcode próprias (TTF/OTF, licença OFL ou própria), geradas por script a partir das tabelas de padrões das normas, com codificadores `font-encoder`, para uso no design e na exportação XLSX, sem depender de fontes comerciais.
---

# Fase 10: Fontes de barcode próprias

**Pré-requisitos:** fase 4 (infraestrutura de `fonts/` e do tipo de extensão `font-encoder`) e fase 5 (elemento Barcode). Pode andar em paralelo com a fase 7.

## Por que existe
- A **exportação XLSX/CSV** não desenha vetores. A forma padrão de levar barcode para planilhas é uma célula com a string codificada e a fonte de barcode.
- Dá **compatibilidade** com fluxos que já usam fontes de barcode, sem depender de fontes comerciais (ex.: IDAutomation), que não podem ser redistribuídas.
- O **caminho vetorial em WASM continua sendo o principal** no PDF e no preview. A fonte é alternativa, não substituta.

## Escopo inicial (ajustar no SRS)

| Fonte | Simbologia / norma | Codificador necessário |
|---|---|---|
| `NovaBarcode39` | Code 39 e Full ASCII (ISO/IEC 16388) | Delimitadores `*`, verificador mod 43 opcional, mapeamento Full ASCII |
| `NovaBarcode128` | Code 128 / GS1-128 (ISO/IEC 15417) | Escolha dos subconjuntos A/B/C, FNC1, verificador mod 103 |
| `NovaBarcodeEAN` | EAN-13/8, UPC-A/E (ISO/IEC 15420) | Verificador e paridade L/G/R. Avaliar recursos OpenType (`calt`) para que a fonte aceite dígitos diretamente, como faz a Libre Barcode EAN-13 |
| `NovaBarcodeITF` | ITF / ITF-14 (ISO/IEC 16390, GS1) | Pares de dígitos, verificador. Bearer bars ficam fora da fonte e são desenhadas pela engine |

Os demais códigos 1D (Codabar, Code 93, MSI, Telepen…) entram depois, sob demanda. **2D fica fora de escopo:** não há ganho sobre o codificador vetorial.

## Tarefas
1. **Gerador:** script Python com `fontTools` em `tools/fontgen/` (fora do runtime do app). Ele lê uma tabela de padrões (JSON/YAML, com a norma citada em cada arquivo) e gera TTF e OTF.
   - O módulo é um número inteiro de unidades da fonte (ex.: UPM 1000; escolher o módulo de forma que todas as larguras sejam inteiras).
   - Altura de barra, zonas de silêncio (glifos de espaço dedicados) e métricas definidas por parâmetro.
   - Variantes opcionais: com texto legível embaixo das barras e com redução de barra (compensação de espalhamento da tinta), como famílias ou pesos separados.
   - Saída determinística (fixar timestamps e IDs) para que o mesmo script gere sempre o mesmo binário, verificável por hash.
2. **Metadados e licença:** nome da família, versão, `LICENSE` (OFL 1.1 ou própria, **[DECIDIR]**) e `FONTLOG`.
3. **Extensão `font-encoder`:** pacote em `extensions/nova.barcode-fonts-<versão>/` com o manifesto, as fontes em `fonts/` e um codificador por simbologia (WASM ou regras declarativas) que converte o dado na string da fonte.
4. **Integração:**
   - Designer: escolher no elemento Barcode o modo de render "fonte" ou "vetorial", com aviso das limitações do modo fonte.
   - Engine: calcular o tamanho da fonte a partir da largura de módulo desejada (mm → pt), para não depender de tentativa e erro.
   - Exportador XLSX: gravar a string codificada na célula e declarar a família da fonte. Documentar que a fonte precisa estar instalada na máquina de quem abre a planilha.
5. **Documentação:** `fonts/README.md` (como usar e instalar) e `tools/fontgen/README.md` (como regenerar e adicionar uma simbologia).

## Testes
- **Ida e volta:** codificador → texto com a fonte → render Typst → rasterizar → decodificar (`rxing`) → comparar com o dado de origem, para cada fonte e para os casos de borda.
- **Paridade:** comparar a largura dos módulos da fonte com o caminho vetorial no mesmo valor (diferença dentro de uma tolerância definida no SRS).
- **Determinismo:** gerar duas vezes e obter o mesmo hash.
- **XLSX:** abrir no Excel e no LibreOffice com a fonte instalada e decodificar uma captura de tela.
- **Validação da fonte:** checar o arquivo com `fontTools` e com um validador como `fontbakery` (perfil OFL, se for a licença escolhida).

## Entregável
Fontes em `extensions/nova.barcode-fonts-*/fonts/` (ou em `fonts/`, conforme o SRS), gerador versionado, codificadores, testes e linhas novas em `docs/barcode/CONFORMIDADE.md` (modo fonte × modo vetorial).
