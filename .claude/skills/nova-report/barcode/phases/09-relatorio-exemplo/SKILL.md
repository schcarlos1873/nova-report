---
name: nova-report-barcode-09-relatorio-exemplo
description: Criar, após a implementação, relatórios de exemplo com barcodes — a etiqueta de recebimento (estilo AIAG B-10 com Data Identifiers) e um catálogo de todas as simbologias — renderizados por desktop e CLI.
---

# Fase 9: Relatório de exemplo

## Entregáveis
1. `examples/etiqueta_barcodes.nrep`: reproduz o layout de `../../references/exemplo-etiqueta.webp`:
   - Part No. (P), Quantity (Q), Supplier (V), Vendor Batch (1T), Delivery Note (16K), Heat Lot (ZA), Heat Code (ZB), Rev. Level (2P) em Code 39 (ou Code 128, conforme o SRS), com o Data Identifier ANSI MH10.8.2 como prefixo dos dados;
   - "Quick Receive Scan" em Data Matrix com a mensagem ISO/IEC 15434 (formato 06) concatenando os campos;
   - dados vindos de uma fonte (ex.: tabela em `examples/vendas.db` ou dataset novo), uma etiqueta por registro.
2. `examples/catalogo_barcodes.nrep`: uma página por categoria, com cada simbologia suportada, o valor, a norma e o status.
3. Exportação XLSX da etiqueta usando as fontes próprias da fase 10 (uma linha por etiqueta, com a coluna em fonte de barcode).
4. PDFs gerados via `cargo run --release -p nova-cli -- render ...` e conferidos pela suíte de decodificação da fase 8.
5. Atualizar `README.md` e `docs/` com instruções e screenshots.
