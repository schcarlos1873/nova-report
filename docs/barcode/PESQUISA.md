# Barcodes no Nova Report: pesquisa e inventário (fase 1)

> **Data:** 2026-11-28 · **Fase:** 1 de 10 (skill `nova-report/barcode`) · **Status:** concluída, aguardando insumo do usuário para a fase 2 (SRS).
> Esta fase **não alterou código nem dependências** do repositório. O protótipo de medição ficou fora do repositório (scratchpad da sessão) e não foi commitado.

## 1. Resumo executivo

1. **Motor recomendado: Zint (libzint, BSD-3-Clause) compilado para WASM.** Na versão 2.16 ele cobre quase toda a lista pedida. Faltam Code 93i, Tri-Optic, iQR, NEC 2 of 5 e COOP 2 of 5. Os quatro primeiros têm solução fora do Zint (ver §3.6).
2. **O ABI da extensão pode ser o protocolo de plugin do próprio Typst** (`wasm-minimal-protocol`). O WASM do pacote `tiaoma` 0.4.0 (Zint, 820 KB) já devolve uma **representação vetorial neutra** em CBOR: `width`, `height`, `rectangles`, `hexagons`, `circles` e `strings`. É o contrato da proposta de arquitetura, já pronto e testado.
3. **Runtime recomendado: `wasmi` 1.1 executado pela engine em Rust, não pelo `plugin()` do Typst.** O `wasmi` 1.1 **já está no grafo de dependências** (via `typst-library` 0.15.1), então o binário não cresce. Executá-lo direto dá combustível (*fuel*) e limite de memória, que o `plugin()` do Typst não aplica (§4.3). O `wasmtime` é 7 a 9 vezes mais rápido por chamada, mas acrescenta 5,4 MB, leva cerca de 300 ms para compilar a frio e a versão atual (51) exige rustc 1.97 (o projeto usa 1.94).
4. **Decodificador para os testes de ida e volta: `rxing` 0.9.4 (Apache-2.0).** No protótipo ele leu 16 das 17 simbologias geradas pelo Zint. A falha (MaxiCode) veio do rasterizador do protótipo, que não desenhou hexágonos. Várias simbologias pedidas **não têm decodificador aberto em Rust**, e isso conflita com a regra 5 da skill (§6, pergunta P3).
5. **Há uma divergência de nomenclatura a decidir:** "Standard 2 of 5" é **Matrix 2 of 5** no Zint e **Industrial 2 of 5** na BWIPP (§3.3).

## 2. Fontes consultadas

| Fonte | URL | Consulta | Resultado |
|---|---|---|---|
| Zint: cabeçalho público | https://raw.githubusercontent.com/zint/zint/master/backend/zint.h | 2026-11-28 | ✅ lido na íntegra. Versão "2.16.0.9 (dev)", `SPDX-License-Identifier: BSD-3-Clause` |
| Zint: manual (texto) | https://raw.githubusercontent.com/zint/zint/master/docs/manual.txt | 2026-11-28 | ✅ parcial. Cabeçalho "Version 2.16.0.9 / November 2026" |
| Zint: manual (site) | https://zint.org.uk/manual | 2026-11-28 | ❌ HTTP 500 de novo. Usado o `manual.txt` do repositório oficial |
| BWIPP: Symbologies Reference | https://github.com/bwipp/postscriptbarcode/wiki/Symbologies-Reference | 2026-11-28 | ✅ |
| BWIPP: páginas Code 25, Code 93i, Code 93 Extended, BC412, Channel Code, Telepen | `…/wiki/Code-25`, `…/wiki/Code-93i`, `…/wiki/Code-93-Extended`, `…/wiki/BC412`, `…/wiki/Channel-Code`, `…/wiki/Telepen` | 2026-11-28 | ✅ |
| BWIPP: repositório (licença) | https://github.com/bwipp/postscriptbarcode | 2026-11-28 | ✅ MIT |
| bwip-js | https://github.com/metafloor/bwip-js | 2026-11-28 | ✅ 4.11.4 (2026-08-19), BWIPP 2026-05-28. Licença principal **não confirmada** no texto lido. npm devolveu HTTP 403 |
| rxing | https://github.com/rxing-core/rxing e `cargo search` | 2026-11-28 | ✅ 0.9.4 no crates.io, Apache-2.0 |
| tiaoma | https://typst.app/universe/package/tiaoma e https://packages.typst.org/preview/tiaoma-0.4.0.tar.gz | 2026-11-28 | ✅ 0.4.0, "MIT AND BSD-3-Clause". Pacote baixado e inspecionado |
| zint-wasi (fonte do tiaoma) | https://github.com/Enter-tainer/zint-wasi | 2026-11-28 | ✅ README. Versão do Zint embutida **não informada** |
| Typst: plugin WASM | `typst-library-0.15.1/src/foundations/plugin.rs` (código-fonte local) | 2026-11-28 | ✅ usa `wasmi`, sem fuel nem limite de memória |
| Seagull: Tri-Optic | https://barcodeguide.seagullscientific.com/Content/Symbologies/Tri-Optic.htm | 2026-11-28 | ❌ HTTP 404. Fica valendo a leitura anterior da *Table of Symbologies* |
| DENSO WAVE: iQR | https://www.qrcode.com/en/codes/iqr.html | 2026-11-28 | ❌ HTTP 404 |
| Wikipedia: Code 93 | https://en.wikipedia.org/wiki/Code_93 | 2026-11-28 | ✅ não menciona 93i |

Não consultadas (pagas ou fora do escopo desta fase): o texto das normas ISO/IEC e AIM. Elas são citadas só por número. **A edição vigente de cada norma ISO/IEC não foi conferida no catálogo ISO** e fica para a fase 2.

## 3. Tabela final por simbologia

Legenda: ✅ confirmado na fonte da §2 · ❌ não encontrado na fonte · 🅰 aplicação ou variante (sem codificador novo) · **nv** não verificado.
Coluna **rxing**: "teste" = decodificado no protótipo desta fase; "README" = listado como decodificável no README, sem teste próprio; "—" = não listado.

### 3.1 Lineares (1D)

| Simbologia | Norma | Zint (constante) | BWIPP | rxing | Nota |
|---|---|---|---|---|---|
| Code 128 | ISO/IEC 15417 | ✅ `BARCODE_CODE128` (20); `CODE128AB` (60) sem subconjunto C | ✅ `code128` | ✅ teste | Subconjunto A/B/C forçado por escape `\^A` `\^B` `\^C` |
| GS1-128 | GS1 Gen. Specs | ✅ `BARCODE_GS1_128` (16) | ✅ `gs1-128` | README (Code 128) | |
| Code 39 | ISO/IEC 16388 | ✅ `BARCODE_CODE39` (8) | ✅ | ✅ teste | |
| Code 39 Full ASCII | ISO/IEC 16388 | ✅ `BARCODE_EXCODE39` (9) | ✅ | **nv** (modo estendido) | |
| Code 93 | AIM USS-93 (BWIPP cita ANSI/AIM BC5) | ✅ `BARCODE_CODE93` (25) | ✅ `code93`, `code93ext` | ✅ teste | |
| Code 93i | AIM ITS/99-004 (citada pela BWIPP) | ❌ | ✅ `code93i` | — | Especificação pública **não encontrada**. A BWIPP se contradiz: a página 93i chama "Code 93 Extended" de nome errado, e a página Extended diz o mesmo de "93i" |
| Code 11 | AIM USD-8 | ✅ `BARCODE_CODE11` (1) | ✅ | — | |
| Codabar | AIM USS-Codabar / EN 798 | ✅ `BARCODE_CODABAR` (18) | ✅ | ✅ teste | O rxing devolve os dados sem start/stop |
| EAN-13 / JAN-13 | ISO/IEC 15420 | ✅ `BARCODE_EAN13` (15) | ✅ | ✅ teste | JAN = prefixo 45/49, sem codificador próprio 🅰 |
| EAN-8 / JAN-8 | ISO/IEC 15420 | ✅ `BARCODE_EAN8` (10) | ✅ | README | |
| UPC-A | ISO/IEC 15420 | ✅ `BARCODE_UPCA` (34), `UPCA_CHK` (35) | ✅ | ✅ teste | |
| UPC-E | ISO/IEC 15420 | ✅ `BARCODE_UPCE` (37), `UPCE_CHK` (38) | ✅ | README | |
| Add-ons EAN/UPC (2 e 5) | ISO/IEC 15420 | ✅ `EAN_2ADDON` (11), `EAN_5ADDON` (12) ou sufixo `+` | ✅ | README | |
| MSI Plessey | sem norma ISO | ✅ `BARCODE_MSI_PLESSEY` (47) | ✅ `msi` | — | |
| Plessey (UK) | sem norma ISO | ✅ `BARCODE_PLESSEY` (86) | ✅ `plessey` | — | |
| Anker Plessey | sem norma ISO | ❌ | **nv** (a página não foi aberta; o bwip-js não lista um codificador Anker) | — | Confirmar se "Anker" é perfil do Plessey UK |
| Telepen / Telepen Numeric | SB Electronic Systems | ✅ `TELEPEN` (32), `TELEPEN_NUM` (87) | ✅ `telepen`, `telepennumeric` | ✅ teste | |
| Tri-Optic | aplicação sobre Code 39 | ❌ | ❌ | — | 🅰 perfil de Code 39. A estrutura (6 + 2 caracteres) vem da leitura anterior da Seagull; **a página foi revalidada hoje e deu 404** |
| BC412 | SEMI T1-95 | ✅ `BARCODE_BC412` (146) | ✅ `bc412` (opção `semi`; `bc412ibm` e `bc412semi` não existem) | — | |
| Channel Code | ANSI/AIM BC12 | ✅ `BARCODE_CHANNEL` (140) | ✅ `channelcode` | — | |
| GS1 DataBar (todas) | ISO/IEC 24724 | ✅ `DBAR_OMN` (29), `LTD` (30), `EXP` (31), `STK` (79), `OMNSTK` (80), `EXPSTK` (81) | ✅ | ✅ teste (Omni); README (Expanded) | Não estava na lista, mas é pré-requisito do GS1 Composite |

### 3.2 Família 2 de 5

| Simbologia | Norma | Zint | BWIPP | rxing | Nota |
|---|---|---|---|---|---|
| Interleaved 2 of 5 | ISO/IEC 16390 | ✅ `BARCODE_C25INTER` (3) | ✅ | ✅ teste | |
| ITF-14 | GS1 Gen. Specs | ✅ `BARCODE_ITF14` (89) | ✅ | ✅ teste | Bearer bars |
| DUN-14 | GS1 (GTIN-14) | 🅰 de `ITF14` | 🅰 | ✅ (como ITF) | Atenção: o `BARCODE_EAN14` (72) do Zint é GTIN-14 em **GS1-128**, não em ITF. DUN-14 = perfil de ITF-14 |
| Industrial 2 of 5 | sem norma ISO | ✅ `BARCODE_C25IND` (7) | ✅ `industrial2of5` | — | |
| Standard 2 of 5 | sem norma ISO | ✅ `BARCODE_C25STANDARD` (2), "2 of 5 Standard (Matrix)" | alias de Code 25 / Industrial | — | ⚠ **divergência** (§3.3) |
| Matrix 2 of 5 | sem norma ISO | ✅ `C25STANDARD` (alias legado `C25MATRIX`) | ✅ `matrix2of5` | — | |
| Datalogic 2 of 5 | sem norma ISO | ✅ `BARCODE_C25LOGIC` (6) | ✅ `datalogic2of5` | — | |
| IATA 2 of 5 | IATA | ✅ `BARCODE_C25IATA` (4) | ✅ `iata2of5` | — | |
| NEC 2 of 5 | sem norma ISO | ❌ | alias de Code 2 of 5 | — | |
| COOP 2 of 5 | sem norma ISO | ❌ | ✅ `coop2of5` | — | |

### 3.3 Divergência "Standard 2 of 5"

- Zint (`zint.h`): `#define BARCODE_C25STANDARD 2 /* 2 of 5 Standard (Matrix) */`.
- BWIPP (página Code 25): "Also known as: Code 25, Industrial 2 of 5, Standard 2 of 5".

As duas codificações produzem barras diferentes. O rótulo da toolbox precisa deixar claro qual delas o usuário recebe. **Proposta para o SRS:** não expor "Standard 2 of 5" como item próprio. Expor "Industrial 2 of 5" e "Matrix 2 of 5", com "Standard" apenas como sinônimo pesquisável, e o tooltip explicando a ambiguidade. (Pergunta P1.)

### 3.4 Circulares

Nenhum motor (Zint, BWIPP, rxing) tem variante circular. A proposta da arquitetura continua de pé: uma **transformação geométrica na engine** aplicada à sequência de módulos 1D. A saída vetorial do Zint (retângulos com `x` e `width` em módulos) é exatamente a entrada que essa transformação precisa. **Risco:** o rxing não lê símbolos circulares. A validação exigirá um leitor físico ou o desenrolar da imagem por transformação polar inversa, a ser definido no SRS (P4).

### 3.5 2D matriz, empilhados e compostos

| Simbologia | Norma | Zint | BWIPP | rxing | Nota |
|---|---|---|---|---|---|
| QR Code | ISO/IEC 18004 | ✅ `QRCODE` (58) | ✅ | ✅ teste | |
| Micro QR | ISO/IEC 18004 | ✅ `MICROQR` (97) | ✅ | ✅ teste | |
| rMQR | ISO/IEC 23941 | ✅ `RMQR` (145) | ✅ | ✅ teste | |
| iQR | proprietária (DENSO WAVE) | ❌ | ❌ | — | Extensão de terceiro com SDK licenciado |
| Data Matrix ECC 200 | ISO/IEC 16022 | ✅ `DATAMATRIX` (71) | ✅ | ✅ teste | |
| DMRE | ISO/IEC 21471 (fonte: resumo do manual Zint, **nv**) | ✅ opção `DM_DMRE` de `DATAMATRIX` | ✅ | **nv** | |
| Aztec Code | ISO/IEC 24778 | ✅ `AZTEC` (92) | ✅ | ✅ teste | |
| Aztec Runes | ISO/IEC 24778 | ✅ `AZRUNE` (128) | ✅ | — | |
| MaxiCode | ISO/IEC 16023 | ✅ `MAXICODE` (57), hexágonos | ✅ | README; ❌ no teste | A falha veio do rasterizador do protótipo, que ignorou os hexágonos. Repetir na fase 5 |
| Grid Matrix | AIMD014 | ✅ `GRIDMATRIX` (142) | ✅ | — | |
| Han Xin | ISO/IEC 20830 | ✅ `HANXIN` (116) | ✅ | — | |
| DotCode | AIM ISS DotCode | ✅ `DOTCODE` (115), círculos | ✅ | — | |
| PDF417 | ISO/IEC 15438 | ✅ `PDF417` (55) | ✅ | ✅ teste | |
| Compact PDF417 | ISO/IEC 15438 | ✅ `PDF417COMP` (56) | ✅ | **nv** | |
| MicroPDF417 | ISO/IEC 24728 | ✅ `MICROPDF417` (84) | ✅ | — | |
| Codablock F | AIM ISS Codablock F | ✅ `CODABLOCKF` (74) | ✅ | — | |
| Code 16K | AIM USS-16K / EN 12323 | ✅ `CODE16K` (23) | ✅ | — | |
| Code 49 | AIM USS-49 | ✅ `CODE49` (24) | ✅ | — | |
| GS1 Composite CC-A/B/C | ISO/IEC 24723 | ✅ `GS1_128_CC` (131), `DBAR_*_CC` (132–134, 137–139), `UPCA_CC` (135), `UPCE_CC` (136), `EAN8_CC` (148), `EAN13_CC` (149) | ✅ | — (só a parte linear) | |

O Zint traz ainda códigos postais (POSTNET, PLANET, RM4SCC, KIX, Australia Post, USPS IMB…), Ultracode, Code One, LOGMARS, PZN e VIN, que não foram pedidos. A mesma extensão os expõe sem custo extra, se o SRS quiser.

### 3.6 Lacunas e tratamento proposto

| Item | Situação | Proposta |
|---|---|---|
| Code 93i | Só a BWIPP tem; especificação pública não encontrada | Fora da 1ª onda. Reavaliar se o usuário tiver a especificação AIM |
| Tri-Optic | Nenhum motor; perfil de Code 39 | Perfil declarativo (validação de formato) sobre `EXCODE39` |
| DUN-14 | Perfil | Perfil de `ITF14` com validação de GTIN-14 |
| NEC 2 of 5, COOP 2 of 5 | Não estão no Zint; estão na BWIPP | Fora da 1ª onda, ou codificador próprio pequeno se a BWIPP servir de oráculo (P5) |
| Anker Plessey | Não verificado em nenhum motor | Verificar na fase 2 antes de prometer |
| iQR | Proprietária | Só como extensão de terceiro; o núcleo não promete |
| Circular | Nenhum motor | Transformação geométrica na engine |

## 4. Runtime WASM: medições

### 4.1 Protótipo

- Máquina: Apple M4 Pro, macOS, rustc 1.94.0, perfil `release` igual ao do workspace (`lto = "thin"`, `codegen-units = 4`, `strip`).
- Módulo: `zint_typst_plugin.wasm` do tiaoma 0.4.0 (839.948 bytes). Exporta `gen_with_options(opções_cbor, dados)` e importa `typst_env.wasm_minimal_protocol_*`.
- O mesmo host mínimo foi implementado para `wasmi` 1.1.0 e `wasmtime` 47.0.4 (a última versão que compila com rustc 1.94). O caminho "plugin Typst" compilou um documento com `typst` 0.15.1 usando o `lib.typ` do tiaoma.
- Cada medição: 200 repetições de "nova instância + chamada"; mediana e p95 em µs.

### 4.2 Resultados

| Simbologia (dados) | wasmi 1.1, mediana / p95 | wasmtime 47, mediana / p95 |
|---|---|---|
| Code 128 (19 caracteres) | 305 / 421 µs | 45 / 50 µs |
| QR Code (36 caracteres) | 1.229 / 1.248 µs | 140 / 152 µs |
| Data Matrix (38 caracteres) | 691 / 716 µs | 88 / 105 µs |
| PDF417 (35 caracteres) | 804 / 913 µs | 111 / 121 µs |
| Carga e compilação a frio do módulo | **6 ms** | **299 ms** (Cranelift; pode ser reduzido com cache serializado) |

| Binário (release, stripped) | Tamanho | Acréscimo sobre a base (343 KB) |
|---|---|---|
| host wasmi | 2,55 MB | +2,2 MB, **mas o wasmi 1.1 já entra no Nova Report via `typst-library`: acréscimo real ≈ 0** |
| host wasmtime | 7,99 MB | +7,6 MB (nova dependência) |
| Typst 0.15 + fontes embutidas | 41,6 MB | (já faz parte do produto) |

Plugin Typst (`plugin()` do tiaoma, wasmi por baixo), compilação a frio do documento inteiro:

| Documento | Tempo |
|---|---|
| 1 × (Code 128 + QR) | 19 ms |
| 50 × (Code 128 + QR) | 66 ms |
| 500 × (Code 128 + QR) | 711 ms (≈ 0,7 ms por barcode) |
| Recompilação sem mudanças | < 0,1 ms (memoização do Typst) |

### 4.3 Comparação e recomendação

| Critério | Plugin nativo do Typst | wasmi direto (recomendado) | wasmtime direto |
|---|---|---|---|
| Nova dependência | nenhuma | nenhuma (mesma versão do Typst) | sim; a versão atual (51) exige rustc 1.97 |
| Desempenho por chamada | ≈ wasmi | 0,3–1,2 ms | 0,05–0,15 ms |
| Compilação a frio | ≈ wasmi | 6 ms | ~300 ms |
| Sandbox | sem rede/FS/relógio (só importa `typst_env`) | idem, **com fuel e `StoreLimits`** | idem, com fuel/epoch e limites |
| Limite de CPU e memória | ❌ (`plugin.rs` cria `wasmi::Config::default()`, só desliga relaxed SIMD) | ✅ | ✅ |
| Erro estruturado antes do Typst | ❌ (o erro vira diagnóstico de compilação, sem `position`) | ✅ | ✅ |
| Preview no designer (Tauri) | precisa compilar um documento | chamada direta → SVG | chamada direta |
| Transformação circular, HRT, cache por (simbologia, dados, opções) | em Typst script | em Rust | em Rust |

**Recomendação:** a engine executa o codificador com **wasmi 1.1**, adotado como dependência direta na mesma versão do Typst, com fuel e limite de memória. Ela converte o CBOR vetorial em um novo `RenderedElement::Barcode`, que o transpiler emite como `curve`/`rect` em Typst, no padrão do `lib.typ` do tiaoma (um caminho por tinta, em unidades do Zint sob um único `scale`). O ABI v1 da extensão **adota o `wasm-minimal-protocol` do Typst** (`gen_with_options` + CBOR). Assim o mesmo `.wasm` funciona como extensão do Nova Report e como plugin Typst puro, o que facilita depurar e reaproveitar o ecossistema.

Com cache por (simbologia, dados, opções), um relatório de 500 etiquetas com 2 códigos leva ≈ 0,7 s de codificação no pior caso, sem repetição de valores. Se isso não bastar, o `wasmtime` pode entrar depois atrás da mesma porta `BarcodeEncoder`, sem mudar o contrato.

## 5. Mapa de impacto no código

| Camada | Arquivo | Mudança prevista (fase) | Testes atuais |
|---|---|---|---|
| Domínio | `crates/nova-domain/src/report/element.rs:35` | Nova variante `ElementKind::Barcode(BarcodeSpec)` (`#[serde(tag = "type")]` → `"type": "barcode"`). `data_source()` não muda (5) | `report/tests.rs` (11) |
| Domínio | `crates/nova-domain/src/report/validation.rs:241-266` | Barcode sem dados ou expressão, simbologia sem extensão, dimensões abaixo do mínimo (5) | `report/tests.rs` |
| Domínio | `crates/nova-domain/src/report/mod.rs:32` | `CURRENT_SCHEMA_VERSION = "1.0"`. Variante nova + `serde` = **binário antigo não abre `.nrep` com barcode** (erro de variante desconhecida). Propor `1.1` (5) | — |
| Aplicação | `crates/nova-application/src/use_cases/documents.rs:63` | Checar expressão do barcode como já se faz com `Expression` (5) | — |
| Aplicação | `crates/nova-application/src/ports.rs` | Porta `BarcodeEncoder` + `ExtensionRegistry` (4) | — |
| Novo crate | `crates/nova-extensions` | Descoberta, manifesto, integridade, sandbox wasmi, fontes (4) | a criar |
| Engine | `crates/nova-engine/src/layout/processor.rs:237-346` | Avaliar dados por linha (Rhai, como `Expression`), chamar o codificador, emitir `RenderedElement::Barcode` ou placeholder com aviso (`self.warn`) (5) | `layout/processor/tests.rs` (9) |
| Engine | `crates/nova-engine/src/render/model.rs:17` | `RenderedElement::Barcode { x_mm, y_mm, width_mm, height_mm, plot, fill, hrt, layout }` (5) | — |
| Engine | `crates/nova-engine/src/render/transpiler.rs:119` | Emitir caminhos vetoriais; circular como transformação (5, 7) | `transpiler.rs` (3) |
| Engine | `crates/nova-engine/src/render/world.rs:16-30` | `FontLibrary::load` só lê fontes embutidas e do sistema. Acrescentar `fonts/` do projeto e das extensões (4, 10) | — |
| Engine | `crates/nova-engine/src/export/mod.rs:36` | O XLSX exporta **DataFrames**, não o layout. Barcode em XLSX = coluna com string codificada para fonte (10) | `export/mod.rs` (2) |
| Desktop (Rust) | `apps/desktop/src-tauri/src/commands.rs` | Comandos `list_extensions`, `encode_barcode_svg`. `app_info` já devolve `fonts` (4, 6) | — |
| Desktop (TS) | `apps/desktop/src/domain/types.ts:84-93`, `domain/factory.ts:29-77` | Tipo `barcode`, prefixo de id e fábrica (6) | **sem testes de frontend** |
| Desktop (TS) | `features/ribbon/Ribbon.tsx:283-286` | Item "Código de barras" na galeria de inserção (6) | — |
| Desktop (TS) | `features/designer/ElementNode.tsx:91-130` | Render no canvas (SVG do comando Tauri como imagem Konva) (6) | — |
| Desktop (TS) | `features/properties/PropertiesPanel.tsx:23-130` | Propriedades a partir do `inputSchema` da extensão (6) | — |
| Desktop (TS) | `state/commands.ts:20` | `TEXT_TYPES`: decidir se barcode entra (fonte do HRT) (6) | — |
| CLI | `crates/nova-cli/src/main.rs:4-41` | `render`, `validate` e `svg` herdam da engine. Novo `extensions list|validate` (4) | `nova-connectors/tests/render_e2e.rs` (2) |
| Exemplos | `examples/` | `etiqueta_barcodes.nrep` (9) | — |

Infraestrutura de teste ausente: **não há golden files** na engine nem testes de frontend. A fase 5 precisa criar o mecanismo (ex.: `crates/nova-engine/tests/golden/` com SVG normalizado).

## 6. Licenças

| Componente | Licença | Fonte | Observação |
|---|---|---|---|
| libzint (backend) | BSD-3-Clause | `zint.h` (SPDX) | Redistribuível, com aviso de copyright |
| Zint CLI / Studio | GPL-3.0+ (segundo resumo do manual, **nv**) | manual §7.1 | **Não usar.** O tiaoma afirma embutir só o backend |
| tiaoma / zint-wasi | MIT AND BSD-3-Clause | `typst.toml` do pacote | O `.wasm` traz `3rdparty_license.html` (inclui textos Apache-2.0 de crates Rust) |
| BWIPP | MIT | repositório | Oráculo de testes; não entra no binário |
| bwip-js | MIT (registro npm, 4.11.4, consultado em 2026-11-28); o repositório inclui também OFL-1.1 da fonte Inconsolata | registry.npmjs.org | Usado no mockup e como oráculo nos testes |
| wasmi 1.1 | MIT/Apache-2.0 | `Cargo.toml` do crate | já presente |
| wasmtime 47 | Apache-2.0 WITH LLVM-exception | `Cargo.toml` do crate | só se adotado |
| rxing 0.9.4 | Apache-2.0 | `Cargo.toml` do crate | `dev-dependency` |
| ciborium 0.2 | Apache-2.0 | `Cargo.toml` do crate | decodificar o CBOR |
| Fontes de barcode comerciais (IDAutomation) | comercial | — | não redistribuir (regra 6) |

## 7. Decodificador para ida e volta

`rxing` 0.9.4 como `dev-dependency`. Decodificado no protótipo, a partir de raster do vetor do Zint (4 px por unidade, zona de silêncio de 20 unidades): Code 128, Code 39, Code 93, EAN-13, UPC-A, ITF, ITF-14, Codabar, Telepen, QR, Micro QR, rMQR, Data Matrix, Aztec, PDF417 e DataBar Omni. São 16 de 17; MaxiCode falhou pelo motivo da §3.5.

**Sem decodificador aberto em Rust:** Code 11, MSI, Plessey, família 2 de 5 (exceto ITF), BC412, Channel Code, Code 16K, Code 49, Codablock F, MicroPDF417, Aztec Runes, Grid Matrix, Han Xin, DotCode, a parte 2D dos compostos e os circulares. Para elas, a alternativa proposta é o **teste diferencial**: comparar a sequência de módulos do Zint com a da BWIPP (oráculo MIT, via bwip-js em Node nos testes) mais um golden file. Isso **não é** a "ida e volta" exigida pela regra 5, por isso a pergunta P3.

## 8. Riscos

1. **Compatibilidade do `.nrep`:** a variante nova quebra a leitura em binários antigos. É preciso subir o `schemaVersion` e ter uma mensagem clara.
2. **Plugin sem limites:** se o render usasse o `plugin()` do Typst, uma extensão com laço infinito travaria a compilação. Isso fica mitigado pela recomendação da §4.3.
3. **Versão do Zint no tiaoma desconhecida:** recompilar o Zint para WASM (zint-wasi) no repositório, com versão fixada, para ter reprodutibilidade e golden files estáveis.
4. **Desempenho do wasmi** em relatórios grandes (≈ 0,3–1,2 ms por código): cache por valor; wasmtime como plano B.
5. **Divergência entre motores** (Standard 2 of 5, misnomers da BWIPP no Code 93): rótulos e testes precisam citar o motor.
6. **Circulares sem validação automática** (rxing não lê).
7. **MSRV:** dependências novas devem respeitar rustc 1.85 (workspace) e 1.94 (instalado). O wasmtime 51 já viola as duas.

## 9. Perguntas para o usuário (entrada da fase 2)

- **P1.** "Standard 2 of 5": aceitar a proposta da §3.3 (mostrar Industrial e Matrix, com Standard como sinônimo explicado) ou seguir uma das convenções (Zint = Matrix; BWIPP/Seagull = Industrial)?
- **P2.** Runtime: aprovar **wasmi direto na engine** com o ABI = `wasm-minimal-protocol` do Typst (§4.3)?
- **P3.** Regra 5 ("sem ida e volta, não é suportada"): para as simbologias sem decodificador Rust (§7), aceitar o **teste diferencial contra a BWIPP + golden** como critério, ou deixá-las como "experimentais" até haver decodificador?
- **P4.** Circulares: qual leitor físico ou critério de aceite? Eles ficam na 1ª onda ou depois?
- **P5.** Code 93i, NEC 2 of 5, COOP 2 of 5 e Anker Plessey: ficam fora da primeira entrega? Alguém tem a especificação AIM do 93i?
- **P6.** Incluir no núcleo, sem custo extra, os postais e outros códigos do Zint que não foram pedidos (POSTNET, RM4SCC, KIX, USPS IMB, Code One, Ultracode)?
- **P7.** Extensões embutidas no binário (núcleo mínimo): só Code 128, QR e Data Matrix, ou o Zint inteiro (≈ 820 KB)?
- **P8.** `schemaVersion` do `.nrep` com barcode: `1.1`, com binário antigo recusando com mensagem, está bom?

## 10. Checklist da fase

- [x] Células ❓ do Zint resolvidas (§3). Exceções justificadas: Anker Plessey (**nv**), Code 39 Full ASCII, DMRE e Compact PDF417 no rxing (**nv**).
- [x] Licença de cada motor e fonte registrada (§6). bwip-js e GPL dos frontends do Zint ficaram **nv**.
- [x] Runtime WASM recomendado com números medidos (§4).
- [x] Mapa de impacto no código com arquivos e testes (§5).
- [x] Perguntas abertas para a fase 2 (§9).
- [ ] Edição vigente de cada norma ISO/IEC: **não conferida**, fica para a fase 2.
