# Catálogo de simbologias: normas e cobertura

> **Status da pesquisa (2026-11-28):** a coluna BWIPP foi confirmada na página *Symbologies Reference* do wiki da BWIPP. A coluna Zint **ainda não foi verificada**: o manual em zint.org.uk estava fora do ar (HTTP 500) e a fase 1 deve confirmá-la. As normas listadas são as referências públicas conhecidas; a fase 1 deve conferir número e edição vigente de cada uma antes de citá-las no SRS.

Legenda de cobertura: ✅ confirmado · ❓ verificar na fase 1 · ❌ sem suporte encontrado · 🅰 é aplicação/variante de outra simbologia (não exige um codificador novo).

## 1. Lineares (1D)

| Simbologia | Norma / especificação | BWIPP | Zint | Observação |
|---|---|---|---|---|
| Code 128 (A/B/C, GS1-128) | ISO/IEC 15417; GS1 General Specifications (GS1-128) | ✅ `code128`, `gs1-128` | ❓ | Base de grande parte das etiquetas logísticas |
| Code 39 | ISO/IEC 16388 | ✅ | ❓ | Dígito verificador mod 43 opcional |
| Code 39 Full ASCII | ISO/IEC 16388 (Anexo Full ASCII) | ✅ (Code 39 Extended) | ❓ | |
| Code 93 | AIM USS-93 | ✅ | ❓ | |
| Code 93i | proprietária/AIM, a verificar | ✅ (listada) | ❓ | Confirmar especificação pública |
| Code 11 | AIM USD-8 | ✅ | ❓ | 1 ou 2 dígitos verificadores |
| Codabar | AIM USS-Codabar / EN 798 | ✅ | ❓ | Start/stop A–D |
| EAN-13 / JAN-13 | ISO/IEC 15420; GS1 General Specifications | ✅ (JAN é alias) | ❓ | JAN = prefixo 45/49 |
| EAN-8 / JAN-8 | ISO/IEC 15420 | ✅ | ❓ | |
| UPC-A / UPC-E | ISO/IEC 15420 | ✅ | ❓ | Add-ons de 2 e 5 dígitos |
| MSI Plessey | sem norma ISO (MSI Data Corp.) | ✅ | ❓ | Mod 10, 11, 1010, 1110 |
| Anker Plessey | sem norma ISO | ✅ (Anker Code) | ❓ | |
| Telepen | especificação SB Electronic Systems | ✅ | ❓ | Modo ASCII e numérico |
| Tri-Optic | aplicação sobre Code 39 Full ASCII (rótulos de mídia) | ❌ não listada | ❓ | 🅰 implementar como perfil de Code 39 Full ASCII: 6 caracteres + 2 de mídia (Seagull) |
| BC412 | SEMI T1-95 | ✅ | ❓ | Marcação de wafers |
| Channel Code | AIM ISS Channel Code | ✅ | ❓ | |

### Família 2 de 5

| Simbologia | Norma | BWIPP | Zint | Observação |
|---|---|---|---|---|
| Interleaved 2 of 5 (ITF) | ISO/IEC 16390 | ✅ | ❓ | |
| ITF-14 | GS1 General Specifications | ✅ | ❓ | Bearer bars |
| DUN-14 | GS1 (GTIN-14 / SCC-14) | 🅰 | 🅰 | Seagull: é ITF-14 com GTIN-14. Implementar como perfil de ITF-14 |
| Industrial 2 of 5 | sem norma ISO | ✅ (alias de Code 2 of 5) | ❓ | |
| Standard 2 of 5 | sem norma ISO | ❓ não encontrada na página | ❓ | Em muitos fornecedores é sinônimo de Industrial 2 of 5; confirmar |
| Matrix 2 of 5 | sem norma ISO | ✅ | ❓ | |
| Datalogic 2 of 5 | sem norma ISO | ✅ | ❓ | |
| IATA 2 of 5 | IATA | ✅ | ❓ | |
| NEC 2 of 5 | sem norma ISO | ✅ (alias de Code 2 of 5) | ❓ | |
| COOP 2 of 5 | sem norma ISO | ✅ | ❓ | |

### Circulares

| Variante | Tratamento proposto |
|---|---|
| Circular Code 128 / 39 / 93 / Interleaved 2 of 5 | Segundo a Seagull, são versões circulares de simbologias lineares, e não uma simbologia nova. **Proposta:** uma transformação de renderização (`layout: "circular"`, com raio interno, raio externo e ângulo inicial) aplicada à sequência de módulos 1D, comum a todas as extensões lineares. Validar com o usuário no SRS e conferir leitura com leitores omnidirecionais ou circulares. |

## 2. 2D matriz

| Simbologia | Norma | BWIPP | Zint | Observação |
|---|---|---|---|---|
| QR Code | ISO/IEC 18004 | ✅ | ❓ | Níveis de correção de erro L/M/Q/H; GS1 QR |
| Micro QR | ISO/IEC 18004 | ✅ | ❓ | |
| rMQR (extra) | ISO/IEC 23941 | ✅ | ❓ | Não pedido, mas está nos mesmos motores |
| iQR Code | proprietária (DENSO WAVE) | ❌ | ❓ | Sem codificador aberto encontrado. Exige licença ou SDK comercial; deixar como extensão de terceiro |
| Data Matrix ECC 200 | ISO/IEC 16022 | ✅ | ❓ | GS1 DataMatrix, DMRE |
| Aztec Code | ISO/IEC 24778 | ✅ | ❓ | |
| Aztec Runes | ISO/IEC 24778 | ✅ | ❓ | |
| MaxiCode | ISO/IEC 16023 | ✅ | ❓ | Modos 2 a 6 (UPS) |
| Grid Matrix | AIMD014 | ✅ | ❓ | |
| Han Xin Code | ISO/IEC 20830 | ✅ | ❓ | |
| DotCode | AIM ISS DotCode | ✅ | ❓ | |

## 3. 2D empilhados

| Simbologia | Norma | BWIPP | Zint |
|---|---|---|---|
| PDF417 | ISO/IEC 15438 | ✅ | ❓ |
| MicroPDF417 | ISO/IEC 24728 | ✅ | ❓ |
| Compact (Truncated) PDF417 | ISO/IEC 15438 | ✅ | ❓ |
| Codablock F | AIM ISS Codablock F | ✅ | ❓ |
| Code 16K | AIM USS-16K / EN 12323 | ✅ | ❓ |
| Code 49 | AIM USS-49 | ✅ | ❓ |

## 4. Compostos

| Simbologia | Norma | BWIPP | Zint |
|---|---|---|---|
| GS1 Composite (CC-A, CC-B, CC-C) com EAN/UPC, GS1-128, GS1 DataBar | ISO/IEC 24723; GS1 General Specifications | ✅ | ❓ |

## Normas transversais (aplicam-se a todas)

- **ISO/IEC 15416** (qualidade de impressão 1D) e **ISO/IEC 15415** (2D): base dos critérios de dimensão mínima, zona de silêncio e contraste do SRS.
- **ISO/IEC 15424**: identificadores de simbologia (`]C1`, `]d2`...).
- **ISO/IEC 15434** e **ANSI MH10.8.2**: sintaxe de mensagem e Data Identifiers (usados na etiqueta de exemplo).
- **GS1 General Specifications**: Application Identifiers, FNC1, GTIN e dígitos verificadores.

## Avaliação dos motores (a confirmar na fase 1)

| Motor | Forma | Licença | Encaixe no Nova Report |
|---|---|---|---|
| **Zint** (libzint) | C. Já existe compilado para WASM (`tiaoma` no Typst Universe, `zint-wasm` no JSR) | BSD-3-Clause (backend) | Forte candidato. WASM em sandbox, saída vetorial, cobre quase toda a lista |
| **BWIPP / bwip-js** | PostScript e JS | MIT | Maior cobertura confirmada. Em JS: serve ao designer, mas o render Rust/Typst precisaria de um runtime JS. Ótimo como **oráculo** de testes |
| **tiaoma** (pacote Typst) | Zint em WASM como plugin Typst | MIT | Prova de que o caminho "plugin WASM dentro do Typst" funciona na engine atual (typst 0.15) |
| Crates Rust (`qrcode`, `datamatrix`, `barcoders`, `rxing`) | Rust nativo | MIT/Apache | Cobertura parcial. `rxing` (porte do ZXing) serve como **decodificador** nos testes de ida e volta |
| Fontes de barcode (ex.: IDAutomation) | TTF/OTF + codificador | Comercial | Exigem codificador (start/stop, verificador). Suporte apenas como extensão do tipo `font-encoder`, com o arquivo de fonte fornecido pelo usuário |
