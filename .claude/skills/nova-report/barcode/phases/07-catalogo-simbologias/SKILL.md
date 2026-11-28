---
name: nova-report-barcode-07-catalogo-simbologias
description: Entregar as simbologias pedidas como extensões, em ondas, cada uma com schema de opções, amostras válidas e inválidas, golden files e teste de ida e volta com decodificador.
---

# Fase 7: Catálogo de simbologias

## Ondas (ajustar conforme o SRS)
1. **Núcleo linear:** Code 128/GS1-128, Code 39 (+ Full ASCII), Code 93, EAN-13/8, JAN-13/8, UPC-A/E, ITF, ITF-14, DUN-14 (perfil), Codabar.
2. **Núcleo 2D:** QR, Micro QR, Data Matrix ECC 200 (+GS1), Aztec, PDF417.
3. **Lineares adicionais:** Code 93i, Code 11, MSI Plessey, Anker Plessey, Telepen, Tri-Optic (perfil de Code 39 Full ASCII), BC412, Channel Code, família 2 of 5 (Industrial, Standard, Matrix, Datalogic, IATA, NEC, COOP).
4. **2D e empilhados adicionais:** Aztec Runes, MaxiCode, Grid Matrix, Han Xin, DotCode, MicroPDF417, Compact PDF417, Codablock F, Code 16K, Code 49.
5. **Compostos:** GS1 Composite CC-A/B/C.
6. **Circulares:** Circular Code 128/39/93/I2of5, via transformação da fase 5.
7. **Fora do núcleo:** iQR (exige licença ou SDK de terceiro) e extensões `font-encoder` (ex.: IDAutomation, com fonte fornecida pelo usuário).

## Por simbologia (Definition of Done)
- Entrada no manifesto com `standard`, `inputSchema`, `defaults`.
- `samples/`: casos válidos, inválidos e de borda (comprimento máximo, verificadores, caracteres especiais, FNC1).
- Golden SVG.
- Ida e volta: codificar → renderizar → decodificar (ex.: `rxing`) → comparar dados. Quando não houver decodificador aberto, documentar e comparar com o oráculo BWIPP (bwip-js) módulo a módulo.
- Atualizar a matriz de conformidade em `docs/barcode/CONFORMIDADE.md`.
