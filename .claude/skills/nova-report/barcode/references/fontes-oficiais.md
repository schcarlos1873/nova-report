# Fontes oficiais e de referência

| Fonte | Uso | Status do acesso (2026-11-28) |
|---|---|---|
| Seagull: Table of Symbologies: https://barcodeguide.seagullscientific.com/content/Table_of_Symbologies.htm | Classificação (linear, empilhado, matriz, composto, padrão de aplicação). Define DUN-14 e Tri-Optic como aplicações. Diz que "some linear symbologies support versions that are circular" | ✅ lido |
| Seagull: gerador online: https://barcodegenerator.seagullscientific.com/ | Gerar amostras de referência visual para comparar no mockup e nos golden files | não lido (interativo) |
| IDAutomation: Barcode Fonts: https://www.idautomation.com/barcode-fonts/ | Modelo de "fonte + codificador" | ❌ HTTP 403 para acesso automatizado; consultar manualmente |
| BWIPP: Symbologies Reference: https://github.com/bwipp/postscriptbarcode/wiki/Symbologies-Reference | Lista de simbologias e aliases; cada página traz opções e normas | ✅ lido |
| bwip-js: https://www.npmjs.com/package/bwip-js | Porte JS da BWIPP (`bwip-js --symbols`) | ✅ |
| Zint Manual: https://zint.org.uk/manual | Tabela `BARCODE_*`, opções por simbologia | ❌ HTTP 500 na pesquisa; repetir na fase 1 |
| tiaoma (Typst Universe): https://typst.app/universe/package/tiaoma | Zint em WASM como plugin Typst | ✅ |
| zint-wasm (JSR): https://jsr.io/@zshzebra/zint-wasm | Zint em WASM para JS (designer) | ✅ |
| GS1 General Specifications: https://www.gs1.org/standards/barcodes-epcrfid-id-keys/gs1-general-specifications | AIs, GTIN, ITF-14, GS1-128, DataMatrix, Composite | verificar a edição vigente |
| ISO/IEC (catálogo): https://www.iso.org | Normas citadas em `simbologias.md` | pagas: citar número e edição, não copiar texto |
| AIM: https://www.aimglobal.org | Especificações ISS/USS | verificar |
| VS Code: Extension Manifest: https://code.visualstudio.com/api/references/extension-manifest | Modelo do `extension.json` (`contributes`, `engines`, ativação) | modelo conceitual |
| Typst: Plugins (WASM): https://typst.app/docs/reference/foundations/plugin/ | Contrato de plugin WASM no Typst | verificar na versão 0.15 |
