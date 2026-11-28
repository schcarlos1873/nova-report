# SRS: Barcodes e extensões plug-and-play do Nova Report

> **Versão:** 1.0 (aprovada em 2026-11-28) · **Data:** 2026-11-28 · **Fase:** 2 de 10 (skill `nova-report/barcode`)
> **Base:** `docs/barcode/PESQUISA.md` (fase 1) e `docs/barcode/DECISOES.md` (D-01 a D-04).
> **Estrutura:** ISO/IEC/IEEE 29148, adaptada a produto desktop.
> **Status:** aprovado (ver `DECISOES.md`, D-05 a D-14). Os itens da §9 foram decididos. Nada aqui está implementado.

---

## 1. Introdução

### 1.1 Propósito

Especificar os requisitos para que o Nova Report gere códigos de barras 1D, 2D, empilhados, compostos e circulares em relatórios e etiquetas, por meio de **extensões plug-and-play** (pasta `extensions/`) e **fontes** (pasta `fonts/`), com paridade entre o designer desktop, o preview, a CLI e a exportação.

### 1.2 Escopo

Dentro do escopo:
- elemento **Barcode** no `.nrep`, no designer e na engine;
- extensões do tipo `wasm-encoder`, `font-encoder` e `font-pack`, com descoberta, validação, sandbox e diagnóstico;
- extensão de referência `nova.barcode-zint` (Zint 2.16 em WASM);
- modo circular para simbologias lineares (experimental, D-04);
- fontes de barcode próprias (fase 10) e uso em XLSX;
- comandos Tauri e da CLI.

Fora do escopo: ver §8.

### 1.3 Glossário

| Termo | Definição |
|---|---|
| Módulo | Menor elemento (barra, espaço ou célula) de um símbolo |
| X-dimension (X) | Largura nominal de um módulo, em mm |
| Zona de silêncio | Área livre obrigatória ao redor do símbolo, em múltiplos de X |
| HRT | *Human Readable Text*: texto legível impresso junto do símbolo 1D |
| ECC | *Error Correction Code*: nível de correção de erro em 2D (ex.: QR L/M/Q/H) |
| AI | *Application Identifier* GS1 (ex.: `(01)` GTIN, `(10)` lote) |
| DI | *Data Identifier* ANSI MH10.8.2 (ex.: `P` peça, `Q` quantidade) |
| FNC1 | Caractere de função que marca dados GS1 e separa AIs de tamanho variável |
| Simbologia | Regra de codificação (Code 128, QR…) |
| Aplicação/perfil | Uso padronizado de uma simbologia (GS1-128, DUN-14, Tri-Optic) |
| Variante de renderização | Mudança geométrica sem mudar a codificação (circular) |
| Extensão | Pacote em `extensions/<id>-<versão>/` com um manifesto `extension.json` |
| Plot | Representação vetorial neutra devolvida pelo codificador (§5.3) |
| `DEC` / `DIF` | Critérios de verificação: decodificação com `rxing` / teste diferencial contra a BWIPP + golden (D-03) |

### 1.4 Referências normativas

As normas são citadas por número. A **edição vigente não foi conferida** no catálogo ISO e deve ser registrada antes da fase 8 (R-07).

- ISO/IEC 15417 (Code 128), 16388 (Code 39), 15420 (EAN/UPC), 16390 (ITF), 18004 (QR, Micro QR), 23941 (rMQR), 16022 (Data Matrix), 21471 (DMRE, edição não verificada), 24778 (Aztec), 16023 (MaxiCode), 20830 (Han Xin), 15438 (PDF417), 24728 (MicroPDF417), 24723 (Composite), 24724 (GS1 DataBar).
- ISO/IEC 15416 e 15415 (qualidade de impressão 1D e 2D), 15424 (identificadores de simbologia), 15434 (sintaxe de mensagem).
- ANSI MH10.8.2 (Data Identifiers). GS1 General Specifications (edição a conferir).
- AIM: USS-93, USD-8 (Code 11), USS-Codabar, ISS Codablock F, USS-16K, USS-49, ISS DotCode, AIMD014 (Grid Matrix), ANSI/AIM BC12 (Channel Code). SEMI T1-95 (BC412).
- Motor: Zint 2.16 (`zint.h`, `docs/manual.txt`). Oráculo: BWIPP (wiki *Symbologies Reference*).

---

## 2. Visão geral

### 2.1 Atores

| Ator | Objetivo |
|---|---|
| Designer de relatório | Inserir e configurar barcodes, ver o preview, exportar |
| Autor de extensão | Empacotar um codificador ou fonte, validar e distribuir |
| Operador da CLI | Renderizar e validar relatórios e extensões em lote ou em CI |
| Administrador | Instalar, habilitar e bloquear extensões numa estação ou projeto |

### 2.2 Restrições

- **C-01** Tauri 2, React/TypeScript, React-Konva (desktop); workspace Rust com edição 2024 e `rust-version = 1.85`.
- **C-02** Typst 0.15 (`typst`, `typst-pdf`, `typst-svg`, `typst-layout`) como único caminho de renderização.
- **C-03** Runtime WASM: `wasmi` 1.1, mesma versão que o `typst-library` 0.15.1 usa (D-02).
- **C-04** `.nrep` com `schemaVersion` `1.x`: o leitor atual recusa versões que não começam com `1.` (`crates/nova-domain/src/report/mod.rs:160`).
- **C-05** Novas dependências devem compilar com rustc 1.85 (MSRV do workspace).
- **C-06** Interface e mensagens em português brasileiro.

### 2.3 Suposições

- **S-01** O `.wasm` do Zint será recompilado no repositório a partir do `zint-wasi`, com a versão do Zint fixada, em vez de usar o binário do tiaoma (PESQUISA R-3).
- **S-02** As opções do Zint passam pelo plugin com os nomes do `zint-wasi` (ex.: `height`, `scale`, `option-1..3`, `input-mode`, `eci`, `primary`, `quiet-zones`). A lista exata é fixada no `inputSchema` na fase 4.
- **S-03** Expressões seguem a sintaxe atual: `Fields.<coluna>`, `Params.<nome>`.

---

## 3. Requisitos funcionais

Prioridade MoSCoW: **M** obrigatório, **S** deveria, **C** poderia, **W** não nesta entrega.

### 3.1 Elemento Barcode no designer

| ID | Requisito | Pri. | Critério de aceite |
|---|---|---|---|
| RF-BC-EL-01 | O designer deve permitir inserir um elemento Barcode pela galeria de inserção do Ribbon e pela toolbox lateral | M | Clicar em "Código de barras" e depois na banda cria o elemento com a simbologia padrão (Code 128) e tamanho 50 × 15 mm |
| RF-BC-EL-02 | O valor do barcode deve aceitar um texto fixo, um campo (`Fields.x`), um parâmetro (`Params.x`) ou uma expressão Rhai | M | Os quatro modos renderizam o valor esperado em teste de engine; a expressão é validada pelo verificador existente (`check_expression`) |
| RF-BC-EL-03 | A simbologia deve ser escolhida numa lista agrupada por categoria (Linear, 2D matriz, Empilhado, Composto, Postal), com busca por nome e sinônimo | M | Buscar "Matrix 2 of 5" encontra "Standard 2 of 5" (D-01); buscar "JAN" encontra EAN-13 |
| RF-BC-EL-04 | O painel de propriedades deve mostrar as propriedades comuns (posição, tamanho, cor da barra, cor do fundo, rotação, visibilidade) e as específicas da simbologia, geradas do `inputSchema` da extensão | M | Trocar Code 128 por QR troca o grupo específico (ex.: aparece "Correção de erro L/M/Q/H") sem perder as propriedades comuns |
| RF-BC-EL-05 | A seleção múltipla de barcodes deve permitir a edição em lote das propriedades comuns, com estado misto para valores divergentes | S | Dois barcodes com alturas diferentes mostram altura "—"; editar a cor não altera a altura |
| RF-BC-EL-06 | O canvas deve exibir o barcode real (gerado pela mesma engine do PDF), atualizado ao editar, com placeholder enquanto calcula | M | O SVG do canvas tem o mesmo número de módulos que o PDF (teste de paridade); a atualização após editar leva no máximo 300 ms com dado fixo |
| RF-BC-EL-07 | Com dado vindo de campo ou expressão, o canvas deve usar um valor de amostra válido para a simbologia (declarado pela extensão em `samples`), indicando visualmente que é amostra | S | O selo "amostra" aparece; o valor real é usado no preview |
| RF-BC-EL-08 | O tamanho deve ter dois modos: **por X-dimension** (mm por módulo; a largura é derivada) e **ajustar à caixa** (`contain`/`stretch`) | M | No modo X, X = 0,33 mm gera largura = nº de módulos × 0,33 mm ± 0,01 mm |

### 3.2 Validação

| ID | Requisito | Pri. | Critério de aceite |
|---|---|---|---|
| RF-BC-VAL-01 | Em tempo de design, dados fixos inválidos devem ser apontados no painel de propriedades e na lista de problemas do documento, com a mensagem do codificador e a posição do caractere | M | "12A4" em EAN-13 → "Caractere inválido 'A' na posição 3; EAN-13 aceita só dígitos" |
| RF-BC-VAL-02 | Em tempo de render, um valor inválido numa linha não deve abortar o relatório: o elemento vira um placeholder de erro e um aviso entra em `warnings` com o id do elemento e a linha | M | Relatório com 1 linha inválida em 100 gera 99 símbolos, 1 placeholder e 1 aviso; a CLI termina com código 0 e imprime o aviso |
| RF-BC-VAL-03 | A validação do documento deve recusar: simbologia sem extensão disponível (aviso, não erro), dado vazio, X-dimension abaixo do mínimo declarado pela extensão, e caixa menor que o símbolo no modo X | M | Cada caso tem teste em `nova-domain` ou `nova-engine` |
| RF-BC-VAL-04 | Deve existir opção para rejeitar o render inteiro (modo estrito) em vez de usar placeholder | C | `nova-report render --strict-barcodes` termina com código ≠ 0 na primeira falha |

### 3.3 Texto legível (HRT)

| ID | Requisito | Pri. | Critério de aceite |
|---|---|---|---|
| RF-BC-HRT-01 | Simbologias lineares devem permitir mostrar ou ocultar o HRT | M | `showText: false` remove as strings do plot |
| RF-BC-HRT-02 | O HRT deve ter posição (abaixo/acima), família, tamanho e alinhamento configuráveis, com fonte do seletor de fontes existente | S | A fonte escolhida aparece no PDF (`pdffonts`) |
| RF-BC-HRT-03 | O HRT deve permitir um texto alternativo (expressão) diferente do dado codificado, ex.: GS1 com parênteses | S | Dado `0109501101020917` + HRT `(01)09501101020917` |
| RF-BC-HRT-04 | EAN/UPC devem manter o HRT na posição normativa (dígitos fora das barras de guarda), conforme o motor | M | Golden de EAN-13 igual ao do Zint |

### 3.4 Rotação e modo circular

| ID | Requisito | Pri. | Critério de aceite |
|---|---|---|---|
| RF-BC-ROT-01 | Todo barcode deve aceitar rotação de 0°, 90°, 180° e 270°, com a caixa do elemento acompanhando | M | Decodificação `DEC` passa nas 4 rotações para Code 128 e QR |
| RF-BC-ROT-02 | Simbologias lineares com `supportsCircular` devem aceitar `layout: "circular"` com raio interno, raio externo (ou altura da barra) e ângulo inicial | M (experimental, D-04) | O plot circular é gerado de forma determinística; golden SVG estável |
| RF-BC-ROT-03 | O modo circular deve ser marcado como **experimental** na interface até ser aprovado em teste com leitor físico | M | Rótulo "Experimental" visível; a aceitação final só é registrada em `DECISOES.md` após o teste físico |
| RF-BC-ROT-04 | O modo circular deve validar que o perímetro interno comporta todos os módulos com largura ≥ X mínimo | S | Raio pequeno demais gera erro de validação com o raio mínimo sugerido |

### 3.5 GS1 e Data Identifiers

| ID | Requisito | Pri. | Critério de aceite |
|---|---|---|---|
| RF-BC-GS1-01 | Simbologias GS1 (GS1-128, GS1 DataMatrix, GS1 QR, DataBar, Composite) devem aceitar dados com AIs entre parênteses `(01)…(10)…` e inserir FNC1 conforme as GS1 General Specifications, pelo motor | M | `(01)09501101020917(17)190508(10)ABCD1234` em GS1-128 decodifica com o prefixo `]C1` e o separador GS correto |
| RF-BC-GS1-02 | Dígitos verificadores obrigatórios (EAN/UPC, ITF-14, GTIN em AI 01) devem ser calculados quando ausentes e conferidos quando presentes | M | GTIN com verificador errado → erro com o dígito esperado |
| RF-BC-GS1-03 | Verificadores opcionais (Code 39 mod 43, Code 11, MSI, Code 93) devem ser opção da simbologia | S | Opção visível no painel; golden com e sem verificador |
| RF-BC-GS1-04 | Perfis de aplicação devem ser declaráveis no manifesto sem um codificador novo: **DUN-14** (ITF-14 + GTIN-14), **Tri-Optic** (Code 39 Full ASCII + validação de formato), **JAN** (EAN com prefixo 45/49) | S | Os perfis aparecem na lista; o dado fora do formato do perfil é rejeitado |
| RF-BC-GS1-05 | Mensagens ISO/IEC 15434 com Data Identifiers ANSI MH10.8.2 (formato `[)>`RS`06`…) devem poder ser montadas por uma função de expressão `Barcode.Iso15434(...)` | C | Etiqueta de exemplo (fase 9) decodifica com os DIs P, Q, 1T e S |

### 3.6 Extensões

| ID | Requisito | Pri. | Critério de aceite |
|---|---|---|---|
| RF-BC-EXT-01 | O Nova Report deve descobrir extensões nas pastas, em ordem de precedência: `<pasta do .nrep>/extensions` → `<dados do usuário>/NovaReport/extensions` → embutidas | M | Uma extensão copiada para uma pasta aparece após "Recarregar" ou ao reiniciar, sem recompilar |
| RF-BC-EXT-02 | A instalação é copiar a pasta. O painel de Extensões deve oferecer também "Instalar de pasta…" e "Instalar de .zip…", que copiam e validam | S | Instalar um `.zip` válido cria `<dados do usuário>/NovaReport/extensions/<id>-<versão>/` |
| RF-BC-EXT-03 | Cada extensão deve poder ser habilitada e desabilitada por estação, com persistência fora do `.nrep` | M | Desabilitar `nova.barcode-zint` faz os barcodes dela virarem placeholder sem apagar dados |
| RF-BC-EXT-04 | Ao carregar, o manifesto deve ser validado contra o JSON Schema (§5.2), a compatibilidade `engines` conferida e a integridade `sha256` do `main` verificada | M | Cada falha tem teste no `nova-extensions` e aparece no painel com causa e arquivo |
| RF-BC-EXT-05 | Quando houver duas versões da mesma extensão, vale a de maior precedência de pasta e, dentro da mesma pasta, a maior versão semver compatível | M | Teste com 1.0.0 e 1.2.0 carrega a 1.2.0 |
| RF-BC-EXT-06 | O painel de Extensões deve listar id, nome, versão, publicador, licença, origem (pasta), estado (ativa, desativada, com erro) e as simbologias contribuídas | M | Revisão de UX na fase 6 |
| RF-BC-EXT-07 | Uma extensão inválida ou que falhe não pode derrubar o app nem a CLI | M | Teste com WASM corrompido, laço infinito e estouro de memória: o app continua e mostra o diagnóstico |
| RF-BC-EXT-08 | Atualizar = substituir a pasta por outra versão. O app deve detectar a troca ao recarregar e invalidar o cache de símbolos daquela extensão | S | Teste com troca de versão e golden diferente |
| RF-BC-EXT-09 | A CLI deve ter `nova-report extensions list` e `nova-report extensions validate <pasta>`, com a mesma lógica do app | M | Mesma saída em JSON (`--json`) que o comando Tauri |
| RF-BC-EXT-10 | Uma extensão pode declarar uma lista de projetos confiáveis; o administrador pode bloquear extensões fora de uma lista de permissões | C | Decidido (D-6): lista de `sha256` permitidos por estação; assinatura fica para depois |
| RF-BC-EXT-11 | A extensão `nova.barcode-zint` deve vir embutida no binário | M | Decidido (D-4): a extensão Zint inteira (≈ 820 KB) |

### 3.7 Fontes

| ID | Requisito | Pri. | Critério de aceite |
|---|---|---|---|
| RF-BC-FNT-01 | O `FontLibrary` deve registrar, além das fontes embutidas e do sistema, as fontes em `<pasta do .nrep>/fonts`, `<dados do usuário>/NovaReport/fonts` e as declaradas em `contributes.fonts` das extensões | M | Uma TTF copiada para `fonts/` aparece em `app_info.fonts` e no seletor |
| RF-BC-FNT-02 | Fontes usadas devem ser embutidas no PDF (subconjunto) pelo Typst | M | `pdffonts` lista a família com `emb = yes` |
| RF-BC-FNT-03 | Ao abrir um `.nrep` com fonte ausente, o app deve avisar e usar a fonte de reserva, sem alterar o documento | M | Aviso na lista de problemas; o `.nrep` salvo continua com o nome original |
| RF-BC-FNT-04 | Cada fonte deve ter licença registrada (arquivo `LICENSE` ao lado ou no manifesto); fontes sem licença são carregadas com aviso | S | Aviso "licença não informada" no painel |

### 3.8 Fontes de barcode próprias (fase 10)

| ID | Requisito | Pri. | Critério de aceite |
|---|---|---|---|
| RF-BC-OWN-01 | O projeto deve gerar por script (`tools/fontgen/`, fontTools) fontes TTF de Code 39, Code 128/GS1-128, EAN/UPC e ITF/ITF-14, a partir de tabelas de padrões que citam a norma | S | Gerar duas vezes produz arquivos idênticos byte a byte |
| RF-BC-OWN-02 | Cada fonte própria deve ter um `font-encoder` que transforma o dado na string da fonte (start/stop, verificador, troca de subconjunto) | S | Ida e volta `DEC` de um PNG rasterizado da fonte |
| RF-BC-OWN-03 | O elemento deve aceitar `render: "vector" \| "font"`; `vector` é o padrão no PDF e no preview | S | A troca muda só o modo de desenho, não os dados |
| RF-BC-OWN-04 | No modo fonte, a engine deve converter a X-dimension (mm) em tamanho de fonte (pt) | S | Paridade com o vetorial: diferença de largura total ≤ 2 % (D-7) |
| RF-BC-OWN-05 | Na exportação XLSX/CSV, uma coluna derivada de barcode deve sair como a string codificada para a fonte, e no XLSX com a fonte aplicada à célula | C | Abrir o XLSX no Excel com a fonte instalada mostra um símbolo decodificável. Observação: a exportação XLSX atual trabalha com DataFrames (`export/mod.rs:36`), não com o layout |
| RF-BC-OWN-06 | Licença das fontes próprias | S | Decidido (D-8): OFL-1.1 |

### 3.9 Comportamento sem a extensão

| ID | Requisito | Pri. | Critério de aceite |
|---|---|---|---|
| RF-BC-MISS-01 | Um `.nrep` com barcode de extensão ausente ou desativada deve abrir normalmente | M | Teste de abertura sem extensões |
| RF-BC-MISS-02 | O elemento deve aparecer como placeholder com o texto "Extensão `<id>` ≥ `<versão>` não encontrada: `<simbologia>`", no canvas, no preview e no PDF | M | Golden do placeholder |
| RF-BC-MISS-03 | Salvar o documento deve preservar todos os campos do elemento, inclusive opções desconhecidas pela versão local da extensão | M | Abrir, salvar e comparar o JSON: sem diferença no elemento |

---

## 4. Requisitos não funcionais

| ID | Requisito | Métrica e critério | Base |
|---|---|---|---|
| RNF-BC-FID-01 | Saída vetorial | Nenhum barcode é rasterizado no PDF ou no SVG; a contagem de imagens raster no PDF é 0 | arquitetura |
| RNF-BC-FID-02 | Dimensão exata | Largura do módulo no PDF = X ± 0,005 mm; zona de silêncio ≥ o mínimo da simbologia informado pelo motor | ISO/IEC 15416/15415 |
| RNF-BC-FID-03 | Cores CMYK preservadas | Cor CMYK de barra continua CMYK no PDF | tiaoma faz o mesmo |
| RNF-BC-DET-01 | Determinismo | Mesma entrada → plot CBOR idêntico byte a byte, e SVG idêntico, em macOS, Windows e Linux | golden files |
| RNF-BC-PRF-01 | Tempo por símbolo | p95 ≤ 2 ms por codificação (instância + chamada) com wasmi, para QR de até 100 caracteres, em máquina de referência | medido: 1,25 ms p95 (QR 36 caracteres, M4 Pro) |
| RNF-BC-PRF-02 | Etiquetas em volume | 1.000 etiquetas (1 Code 128 + 1 QR cada, valores distintos) codificadas e compiladas em ≤ 4 s na máquina de referência | medido: 500 pares em 0,71 s pelo plugin Typst; meta a confirmar na fase 8 |
| RNF-BC-PRF-03 | Cache | Valores repetidos (mesma simbologia, dados e opções) não chamam o codificador de novo dentro de um render | contador de chamadas em teste |
| RNF-BC-PRF-04 | Carga inicial | Carregar a extensão Zint ≤ 50 ms | medido: 6 ms |
| RNF-BC-SEG-01 | Sandbox | O WASM só pode importar `typst_env.wasm_minimal_protocol_*`; qualquer outra importação reprova a extensão na carga | D-02 |
| RNF-BC-SEG-02 | Limite de CPU | Fuel por chamada (valor padrão a calibrar na fase 4, ≥ 10× o custo medido do maior caso válido); ao esgotar → erro `TIMEOUT` | PESQUISA §4.3 |
| RNF-BC-SEG-03 | Limite de memória | `StoreLimits` com teto padrão de 64 MiB por instância → erro `OUT_OF_MEMORY` | PESQUISA §4.3 |
| RNF-BC-SEG-04 | Integridade | `sha256` do `main` conferido antes de instanciar | §5.2 |
| RNF-BC-SEG-05 | Sem efeitos colaterais | Uma instância nova por chamada (ou reinício garantido do estado), sem estado compartilhado entre chamadas | determinismo |
| RNF-BC-A11Y-01 | Acessibilidade | Painel de Extensões e propriedades navegáveis por teclado, com foco visível; estados (ativa/erro/experimental) com texto ou ícone, não só cor | report-builder |
| RNF-BC-I18N-01 | Idioma | Interface e mensagens em pt-BR; nomes de simbologias e termos normativos mantidos | C-06 |
| RNF-BC-CMP-01 | Compatibilidade `.nrep` | O `schemaVersion` **não muda** (continua `1.0`). O elemento barcode é aditivo. Todo `.nrep` antigo abre na versão nova sem perda e é atualizado (*upgrade*) em memória para o modelo atual; ao salvar, grava no formato atual. Instalações antigas do app precisam ser atualizadas para abrir documentos com barcode | D-5 (decidido) |
| RNF-BC-CMP-02 | Paridade | Desktop, preview, CLI e PDF usam o mesmo caminho de codificação (`nova-engine` + `nova-extensions`) | arquitetura |
| RNF-BC-LIC-01 | Licenças | Cada extensão e fonte declara uma licença SPDX; `THIRD_PARTY.md` lista Zint (BSD-3-Clause), wasmi (MIT/Apache-2.0) e rxing (Apache-2.0, só em testes) | regra 6 |
| RNF-BC-LIC-02 | Sem GPL | Nenhum componente GPL (CLI ou Studio do Zint) é distribuído | PESQUISA §6 |

---

## 5. Contratos

### 5.1 Elemento no `.nrep`

Nova variante de `ElementKind`, com `"type": "barcode"` (`#[serde(tag = "type")]`, `crates/nova-domain/src/report/element.rs:35`). Campos comuns (`id`, `x`, `y`, `width`, `height`, `style`, `visible`) como nos outros elementos.

```jsonc
{
  "id": "bc1",
  "type": "barcode",
  "x": 10, "y": 5, "width": 50, "height": 15,
  "symbology": {
    "extension": "nova.barcode-zint",   // id da extensão
    "minVersion": "1.0.0",              // versão mínima exigida
    "id": "code128",                    // id da simbologia em contributes.symbologies
    "profile": null                      // ex.: "dun14", "tri-optic"
  },
  "valueKind": "expression",            // "text" (padrão) | "expression" (D-9)
  "value": "Fields.lote",               // texto fixo ou expressão Rhai
  "options": { "ecc": "M" },            // validado pelo inputSchema da extensão; desconhecidos preservados
  "size": { "mode": "xdim", "xdim": 0.33 },   // ou { "mode": "fit", "fit": "contain" }
  "rotation": 0,                         // 0 | 90 | 180 | 270
  "layout": { "kind": "linear" },        // ou { "kind": "circular", "innerRadius": 8, "outerRadius": 14, "startAngle": 0 }
  "hrt": { "show": true, "position": "below", "text": null, "fontFamily": null, "fontSize": null },
  "foreground": "#000000",
  "background": null,
  "render": "vector"                     // "vector" | "font" (fase 10)
}
```

Regras:
- `value` segue a convenção de `Expression` (Rhai). Decidido (D-9): o campo `valueKind: "text" | "expression"` (padrão `text`) permite valor fixo sem aspas.
- Campos com valor padrão são omitidos na gravação (`skip_serializing_if`), como no restante do `.nrep`.
- `schemaVersion` não muda (D-5). Documentos antigos passam por *upgrade* na leitura: os campos novos assumem os valores padrão. Não há conversão de arquivo em lote.

### 5.2 Manifesto `extension.json`

JSON Schema completo a publicar em `extensions/schema/extension.schema.json` na fase 4. Campos:

| Campo | Tipo | Obrig. | Regra |
|---|---|---|---|
| `id` | string | sim | `^[a-z0-9-]+\.[a-z0-9-]+$` (`publicador.nome`) |
| `displayName` | string | sim | |
| `version` | string | sim | semver |
| `publisher` | string | sim | igual ao prefixo de `id` |
| `license` | string | sim | expressão SPDX |
| `engines.novaReport` | string | sim | faixa semver |
| `engines.extensionApi` | string | sim | `"1"` |
| `kind` | enum | sim | `wasm-encoder` \| `font-encoder` \| `font-pack` |
| `main` | string | se `kind` ≠ `font-pack` | caminho relativo, sem `..` |
| `integrity` | string | se `main` | `sha256-<base64>` |
| `contributes.symbologies[]` | array | se `wasm-encoder`/`font-encoder` | ver abaixo |
| `contributes.fonts[]` | array | não | `{ path, family, license? }` |

`contributes.symbologies[]`: `id`, `label`, `aliases[]` (busca, ex.: "Matrix 2 of 5"), `category` (`linear` \| `matrix` \| `stacked` \| `composite` \| `postal`), `standard`, `engineSymbology` (ex.: `"Code128"`), `inputSchema` (JSON Schema das opções), `defaults`, `minXdim` (mm), `supportsCircular`, `supportsHrt`, `profiles[]` (`{ id, label, validate: regex, baseOptions }`), `samples` (pasta), `experimental` (bool).

### 5.3 ABI do codificador v1 (D-02)

- Protocolo: `wasm-minimal-protocol` do Typst. Módulo exporta `memory` e funções `fn(len_1: u32, …) -> i32`; importa só `typst_env.wasm_minimal_protocol_write_args_to_buffer(ptr)` e `typst_env.wasm_minimal_protocol_send_result_to_host(ptr, len)`.
- Função obrigatória: `encode(options_cbor, data)`. A extensão Zint mantém o nome `gen_with_options` mapeado no manifesto (`"exports": { "encode": "gen_with_options" }`).
- Entrada 1 (CBOR): `{ symbology: <engineSymbology>, ...opções }`. Entrada 2: bytes do dado (UTF-8 ou binário com `input-mode: data`).
- Retorno 0 = sucesso; resultado CBOR (*plot*):

```text
Plot {
  width: f64, height: f64,                         // unidades do motor
  rectangles: [ { x, y, width, height, ink } ],    // ink: "foreground" | nome de tinta
  hexagons:   [ { x, y, diameter, rotation } ],    // MaxiCode
  circles:    [ { x, y, diameter, width } ],       // DotCode e olho da MaxiCode
  strings:    [ { x, y, fsize, width, halign, rotation, text } ],  // HRT
  moduleSize: f64                                   // unidades por X (a confirmar na fase 4)
}
```

- Retorno ≠ 0: resultado = mensagem UTF-8. Na ABI v1 do Nova Report, extensões novas devem devolver CBOR `{ code, message, position? }` com `code` ∈ `INVALID_CHAR`, `INVALID_CHECK_DIGIT`, `TOO_LONG`, `INVALID_OPTION`, `UNSUPPORTED`. Para mensagens em texto (Zint), o host usa `code = ENCODER_ERROR`.
- Erros do host: `TIMEOUT` (fuel), `OUT_OF_MEMORY`, `BAD_OUTPUT` (CBOR inválido), `IMPORT_DENIED`.

### 5.4 Comandos Tauri

| Comando | Entrada | Saída |
|---|---|---|
| `list_extensions` | — | `[ { id, displayName, version, publisher, license, origin, state, error?, symbologies[] } ]` |
| `set_extension_enabled` | `{ id, enabled }` | estado atualizado |
| `reload_extensions` | — | igual a `list_extensions` |
| `install_extension` | `{ path }` (pasta ou .zip) | extensão instalada ou diagnóstico |
| `encode_barcode_svg` | elemento barcode + valor resolvido | `{ svg, widthMm, heightMm, warnings[] }` ou erro estruturado |
| `app_info` (existente) | — | `fonts` passa a incluir `fonts/` e as fontes das extensões |

### 5.5 CLI

```text
nova-report extensions list [--json]
nova-report extensions validate <pasta> [--json]
nova-report render <arquivo.nrep> … [--extensions <pasta>]… [--no-user-extensions] [--strict-barcodes]
```

Códigos de saída: 0 ok; 1 erro de uso; 2 erro de validação; 3 extensão inválida (só no `validate`).

---

## 6. Matriz de simbologias

**Onda** = entrega da fase 7: **1** lineares essenciais e 2D principais · **2** demais 2D · **3** empilhados e compostos · **4** especiais e circulares · **F** fora desta entrega.
**Verificação:** `DEC` decodificação com `rxing` · `DIF` diferencial contra a BWIPP + golden (D-03) · `GOL` só golden (sem oráculo) · `FIS` leitor físico.

| ID | Simbologia | Norma | Motor (Zint) | Onda | Verificação |
|---|---|---|---|---|---|
| SIM-C128 | Code 128 (A/B/C) | ISO/IEC 15417 | `Code128` | 1 | DEC |
| SIM-GS1-128 | GS1-128 | GS1 Gen. Specs | `GS1128` | 1 | DEC |
| SIM-C39 | Code 39 | ISO/IEC 16388 | `Code39` | 1 | DEC |
| SIM-C39EXT | Code 39 Full ASCII | ISO/IEC 16388 | `ExCode39` | 1 | DEC (modo estendido nv) / DIF |
| SIM-C93 | Code 93 | AIM USS-93 | `Code93` | 1 | DEC |
| SIM-C11 | Code 11 | AIM USD-8 | `Code11` | 2 | DIF |
| SIM-CODABAR | Codabar | AIM USS-Codabar / EN 798 | `Codabar` | 1 | DEC |
| SIM-EAN13 | EAN-13 / JAN-13 | ISO/IEC 15420 | `EAN13` | 1 | DEC |
| SIM-EAN8 | EAN-8 / JAN-8 | ISO/IEC 15420 | `EAN8` | 1 | DEC |
| SIM-UPCA | UPC-A | ISO/IEC 15420 | `UPCA` / `UPCAChk` | 1 | DEC |
| SIM-UPCE | UPC-E | ISO/IEC 15420 | `UPCE` / `UPCEChk` | 1 | DEC |
| SIM-ADDON | Add-ons 2/5 | ISO/IEC 15420 | `EAN2Addon`, `EAN5Addon`, sufixo `+` | 1 | DEC |
| SIM-MSI | MSI Plessey | sem norma ISO | `MSIPlessey` | 2 | DIF |
| SIM-PLESSEY | Plessey (UK) | sem norma ISO | `Plessey` | 2 | DIF |
| SIM-ANKER | Anker Plessey | sem norma ISO | não encontrado | F | — (suporte não verificado em nenhum motor) |
| SIM-TELEPEN | Telepen / Numeric | SB Electronic Systems | `Telepen`, `TelepenNum` | 2 | DEC |
| SIM-TRIOPTIC | Tri-Optic | aplicação (Code 39) | perfil de `ExCode39` | 4 | DEC + validação de formato |
| SIM-BC412 | BC412 | SEMI T1-95 | `BC412` | 4 | DIF |
| SIM-CHANNEL | Channel Code | ANSI/AIM BC12 | `Channel` | 4 | DIF |
| SIM-DBAR | GS1 DataBar (todas) | ISO/IEC 24724 | `DBarOmn`, `DBarLtd`, `DBarExp`, `DBarStk`, `DBarOmnStk`, `DBarExpStk` | 3 | DEC (Omni, Expanded) / DIF |
| SIM-ITF | Interleaved 2 of 5 | ISO/IEC 16390 | `C25Inter` | 1 | DEC |
| SIM-ITF14 | ITF-14 | GS1 Gen. Specs | `ITF14` | 1 | DEC |
| SIM-DUN14 | DUN-14 | GS1 (GTIN-14) | perfil de `ITF14` | 1 | DEC |
| SIM-2OF5-STD | **Standard 2 of 5** (D-01) | sem norma ISO | `C25Standard` (Zint: "2 of 5 Standard (Matrix)") | 2 | DIF contra `matrix2of5` da BWIPP (D-1a) |
| SIM-2OF5-IND | Industrial 2 of 5 | sem norma ISO | `C25Ind` | 2 | DIF |
| SIM-2OF5-MAT | Matrix 2 of 5 | sem norma ISO | alias de SIM-2OF5-STD | 2 | (igual a STD) |
| SIM-2OF5-DL | Datalogic 2 of 5 | sem norma ISO | `C25Logic` | 2 | DIF |
| SIM-2OF5-IATA | IATA 2 of 5 | IATA | `C25IATA` | 2 | DIF |
| SIM-2OF5-NEC | NEC 2 of 5 | sem norma ISO | não suportado | F | D-3 |
| SIM-2OF5-COOP | COOP 2 of 5 | sem norma ISO | não suportado | F | D-3 |
| SIM-C93I | Code 93i | AIM ITS/99-004 | não suportado | F | especificação pública não encontrada |
| SIM-QR | QR Code (+ GS1 QR) | ISO/IEC 18004 | `QRCode` | 1 | DEC |
| SIM-MQR | Micro QR | ISO/IEC 18004 | `MicroQR` | 2 | DEC |
| SIM-RMQR | rMQR | ISO/IEC 23941 | `RMQR` | 2 | DEC |
| SIM-IQR | iQR | proprietária (DENSO WAVE) | — | F | extensão de terceiro |
| SIM-DM | Data Matrix ECC 200 (+ GS1) | ISO/IEC 16022 | `DataMatrix` | 1 | DEC |
| SIM-DMRE | DMRE | ISO/IEC 21471 (edição nv) | `DataMatrix` + `DM_DMRE` | 2 | DIF |
| SIM-AZTEC | Aztec Code | ISO/IEC 24778 | `Aztec` | 2 | DEC |
| SIM-AZRUNE | Aztec Runes | ISO/IEC 24778 | `AzRune` | 2 | DIF |
| SIM-MAXI | MaxiCode | ISO/IEC 16023 | `MaxiCode` | 2 | DEC (rasterizar hexágonos) |
| SIM-GRID | Grid Matrix | AIMD014 | `GridMatrix` | 2 | DIF |
| SIM-HANXIN | Han Xin | ISO/IEC 20830 | `HanXin` | 2 | DIF |
| SIM-DOTCODE | DotCode | AIM ISS DotCode | `DotCode` | 2 | DIF |
| SIM-PDF417 | PDF417 | ISO/IEC 15438 | `PDF417` | 1 | DEC |
| SIM-CPDF417 | Compact PDF417 | ISO/IEC 15438 | `PDF417Comp` | 3 | DEC (nv) / DIF |
| SIM-MPDF417 | MicroPDF417 | ISO/IEC 24728 | `MicroPDF417` | 3 | DIF |
| SIM-CODABLOCK | Codablock F | AIM ISS Codablock F | `CodablockF` | 3 | DIF |
| SIM-C16K | Code 16K | AIM USS-16K / EN 12323 | `Code16k` | 3 | DIF |
| SIM-C49 | Code 49 | AIM USS-49 | `Code49` | 3 | DIF |
| SIM-COMPOSITE | GS1 Composite CC-A/B/C | ISO/IEC 24723 | `*_CC` (11 variantes) | 3 | DEC (parte linear) + DIF |
| SIM-CIRC | Circular (Code 128, 39, 93, ITF) | variante de renderização | transformação na engine | 4 (experimental) | GOL + FIS (D-04) |
| SIM-POSTAL | Postais do Zint (POSTNET, RM4SCC, KIX, IMB…) | normas postais | vários | F | D-2 (oculto por padrão) |

Os nomes de motor seguem os identificadores do plugin `zint-wasi` (ex.: `Code128`, `C25Standard`), conferidos no binário do tiaoma 0.4.0. Os nomes `BARCODE_*` correspondentes estão na PESQUISA §3.

---

## 7. Matriz de rastreabilidade

| Requisito | Origem (norma / decisão / pesquisa) | Teste previsto (fase) |
|---|---|---|
| RF-BC-EL-01..08 | arquitetura-extensoes.md; report-builder (UX) | Testes de engine (5) + revisão de UX (6) |
| RF-BC-VAL-01..04 | PESQUISA §5 (validation.rs, processor `warn`) | `nova-domain` validation + `processor/tests.rs` (5) |
| RF-BC-HRT-01..04 | ISO/IEC 15420 (HRT EAN/UPC); manual Zint | Golden SVG (5, 7) |
| RF-BC-ROT-01 | — | DEC em 4 rotações (5) |
| RF-BC-ROT-02..04 | D-04; Seagull (circulares são versões das lineares) | Golden + teste físico (7, 8) |
| RF-BC-GS1-01..03 | GS1 General Specifications; ISO/IEC 15417, 15424 | DEC com identificador `]C1`, `]d2`, `]Q3` (7) |
| RF-BC-GS1-04 | Seagull (DUN-14, Tri-Optic como aplicações); PESQUISA §3.6 | DEC + validação de perfil (7) |
| RF-BC-GS1-05 | ISO/IEC 15434; ANSI MH10.8.2 | Exemplo da fase 9 decodificado |
| RF-BC-EXT-01..11 | arquitetura-extensoes.md; D-02 | `nova-extensions` unit + CLI e2e (4) |
| RF-BC-FNT-01..04 | world.rs (`FontLibrary`); regra 6 | `pdffonts` + teste de `app_info` (4) |
| RF-BC-OWN-01..06 | fase 10; export/mod.rs | Determinismo + DEC + paridade (10) |
| RF-BC-MISS-01..03 | arquitetura-extensoes.md | Round-trip do JSON + golden do placeholder (5) |
| RNF-BC-FID-* | ISO/IEC 15416/15415 | Medição no PDF (8) |
| RNF-BC-DET-01 | regra 5 (golden) | Golden em CI multiplataforma (8) |
| RNF-BC-PRF-* | PESQUISA §4.2 (medido) | Benchmark (8) |
| RNF-BC-SEG-* | D-02; PESQUISA §4.3 (`plugin.rs` sem limites) | WASM malicioso de teste: laço, memória, import proibido (4) |
| RNF-BC-CMP-01 | C-04; D-5 | Abrir todos os `examples/*.nrep` atuais na versão nova, salvar e reabrir sem diferença semântica (5) |
| RNF-BC-LIC-* | regra 6; PESQUISA §6 | Revisão de `THIRD_PARTY.md` (4) |
| Matriz §6 (DEC/DIF/GOL) | regra 5; D-03 | Suíte por simbologia (7, 8) |

---

## 8. Fora do escopo e riscos

### 8.1 Fora do escopo

- **iQR**: proprietário. Só como extensão de terceiro com SDK licenciado.
- **Code 93i, NEC 2 of 5, COOP 2 of 5, Anker Plessey**: sem motor no Zint ou sem especificação verificada (D-3).
- **Fontes comerciais** (ex.: IDAutomation): não redistribuídas. Podem ser usadas por `font-encoder` com o arquivo fornecido pelo usuário.
- **Impressoras térmicas e linguagens de impressora** (ZPL, EPL, DPL, TSPL): fora desta entrega.
- **Leitura de códigos** pelo produto (scanner, câmera): o `rxing` é usado só em testes.
- **Loja ou registro online de extensões** e atualização automática.
- **Assinatura digital de extensões**: fica para depois (D-6).

### 8.2 Riscos

| ID | Risco | Mitigação |
|---|---|---|
| R-01 | Instalação antiga do app não abre `.nrep` com barcode (erro de variante desconhecida do `serde`) | D-5: atualizar as instalações antigas; nota de versão avisando que documentos com barcode exigem a versão nova |
| R-02 | Extensão maliciosa ou com defeito trava o render | wasmi com fuel e `StoreLimits`; só imports `typst_env` (RNF-BC-SEG-*) |
| R-03 | Versão do Zint no tiaoma desconhecida | Recompilar o zint-wasi com versão fixada (S-01) |
| R-04 | wasmi lento em volume | Cache por valor; `wasmtime` como plano B atrás da porta `BarcodeEncoder` |
| R-05 | Divergência entre motores (Standard 2 of 5, misnomers do Code 93) | D-01; aliases e tooltips explicando |
| R-06 | Circulares sem validação automática | Experimental + teste físico (D-04) |
| R-07 | Edições das normas não conferidas | Conferir antes da fase 8 |
| R-08 | Simbologias só com `DIF` podem herdar um erro comum a Zint e BWIPP | Registrar na matriz de conformidade; reavaliar quando surgir decodificador |
| R-09 | ~~Licença do bwip-js não confirmada~~ | Resolvido em 2026-11-28: o registro npm informa `MIT` para o bwip-js 4.11.4 |
| R-10 | XLSX trabalha com DataFrame, não com layout | RF-BC-OWN-05 como **C**; detalhar na fase 10 |

---

## 9. Itens decididos na aprovação

| ID | Questão | Decisão (2026-11-28) |
|---|---|---|
| **D-1a** | D-01 manda usar "Standard 2 of 5". Qual codificação ele gera? | Seguir o Zint (motor adotado): `C25Standard` = Matrix 2 of 5; "Matrix 2 of 5" vira sinônimo e "Industrial 2 of 5" segue como item separado. O tooltip avisa que em BWIPP/Seagull "Standard" pode significar Industrial |
| D-2 (P6) | Expor os postais e extras do Zint não pedidos? | Não na 1ª entrega (onda F); ficam disponíveis na extensão, ocultos por padrão |
| D-3 (P5) | Code 93i, NEC, COOP e Anker | Fora desta entrega |
| D-4 (P7) | O que vem embutido no binário | A extensão Zint inteira (≈ 820 KB) |
| D-5 (P8) | `schemaVersion` | **Decidido:** não versionar; fazer *upgrade* dos documentos e instalações antigas |
| D-6 | Confiança em extensões | Só lista de `sha256` permitidos por estação nesta entrega; assinatura depois |
| D-7 | Tolerância de paridade fonte × vetor | ≤ 2 % na largura total, X igual |
| D-8 | Licença das fontes próprias | OFL-1.1 |
| D-9 | Valor fixo sem aspas | Sim: `valueKind: "text" \| "expression"`, padrão `text` |

**Gate:** SRS aprovado em 2026-11-28: D-5 com ajuste do usuário e os demais itens com as propostas acima. A fase 3 (mockup navegável) começa. A implementação (fases 4 a 9) só começa depois do mockup aprovado.
