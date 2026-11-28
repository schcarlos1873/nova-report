# Proposta de arquitetura: extensões plug-and-play e fontes

> Proposta para orientar SRS e mockup. Nada aqui está implementado. Decisões marcadas **[DECIDIR]** precisam de aprovação do usuário na fase 2.

## Diretórios

```
nova-report/
├── extensions/                      # pacotes carregados pelo designer, preview e CLI
│   ├── README.md                    # como instalar, criar e validar uma extensão
│   └── <publisher>.<nome>-<versão>/ # ex.: nova.barcode-zint-1.0.0/
│       ├── extension.json           # manifesto (obrigatório)
│       ├── LICENSE
│       ├── README.md
│       ├── encoder.wasm             # motor (quando kind = wasm-encoder)
│       ├── icons/                   # ícones da toolbox (SVG)
│       └── samples/                 # entradas válidas e inválidas + golden files
└── fonts/                           # fontes disponíveis no design (barcode ou texto)
    ├── README.md
    └── <família>/*.ttf|*.otf + LICENSE
```

Locais de busca, em ordem de precedência **[DECIDIR]**: `<projeto>/extensions` → `<dados do usuário>/NovaReport/extensions` → embutidas no binário (núcleo mínimo, ex.: Code 128, QR, Data Matrix). O mesmo vale para `fonts/`.

## Manifesto `extension.json` (inspirado no `package.json` do VS Code)

```jsonc
{
  "id": "nova.barcode-zint",
  "displayName": "Barcodes (Zint)",
  "version": "1.0.0",
  "publisher": "nova",
  "license": "BSD-3-Clause",
  "engines": { "novaReport": "^0.2.0", "extensionApi": "1" },
  "kind": "wasm-encoder",              // wasm-encoder | font-encoder | font-pack
  "main": "encoder.wasm",
  "integrity": "sha256-…",             // conferido antes de carregar
  "capabilities": [],                   // sem rede nem sistema de arquivos; a lista só pode restringir
  "contributes": {
    "symbologies": [
      {
        "id": "code128",
        "label": "Code 128",
        "category": "linear",          // linear | matrix | stacked | composite | postal
        "standard": "ISO/IEC 15417",
        "inputSchema": { "$ref": "schemas/code128.json" },  // JSON Schema das opções
        "defaults": { "showText": true, "quietZone": 10 },
        "supportsCircular": true,
        "samples": "samples/code128/"
      }
    ],
    "fonts": [ { "path": "fonts/…ttf", "family": "…" } ]
  }
}
```

## Contrato do codificador (ABI v1)

- Entrada: `{ symbology, data, options }` (JSON, bytes UTF-8).
- Saída: **representação vetorial neutra**, sem pixels:
  - 1D: lista de larguras de barra e espaço em módulos, texto legível (HRT) e posições;
  - 2D: matriz de módulos (ou pontos, no DotCode e no MaxiCode com hexágonos) e dimensões;
  - erros estruturados: `{ code, message, position }` (ex.: caractere inválido, verificador incorreto, dado longo demais).
- A engine converte essa representação em formas Typst (retângulos, círculos, hexágonos). Preview, PDF, SVG e CLI usam o **mesmo** caminho; o designer chama um comando Tauri que devolve SVG gerado pela mesma engine, para não divergir.
- Determinismo: a mesma entrada produz a mesma saída, byte a byte (golden files).

## Tipos de extensão

| kind | Exemplo | Como renderiza |
|---|---|---|
| `wasm-encoder` | Zint, codificador próprio | WASM em sandbox → vetores → Typst |
| `font-encoder` | **Fontes próprias do Nova Report (fase 10)**, Libre Barcode, IDAutomation (fornecida pelo usuário) | WASM ou tabela declarativa transforma os dados na string da fonte (start/stop/verificador) → texto Typst com a família da fonte |
| `font-pack` | fontes de texto | apenas registra fontes em `FontLibrary` |

## Fontes de barcode próprias (fase 10)

- São geradas por script (`tools/fontgen/`, Python com `fontTools`) a partir de tabelas de padrões que citam a norma. O resultado é determinístico, com licença própria ou OFL, e pode ser distribuído no repositório.
- Escopo inicial: Code 39, Code 128/GS1-128, EAN/UPC e ITF/ITF-14. Códigos 2D ficam fora do modo fonte.
- Uso principal: exportação XLSX/CSV e compatibilidade. No PDF e no preview, o modo vetorial continua sendo o padrão; o modo fonte é opção do elemento (`render: "vector" | "font"`).
- A engine converte a largura de módulo (mm) em tamanho de fonte (pt) para respeitar as dimensões mínimas da norma.

## Execução e segurança

- Runtime WASM em sandbox **[DECIDIR]**: `wasmtime` ou `wasmi` no lado Rust, ou plugin WASM nativo do Typst (modelo `tiaoma`). A fase 1 compara os dois.
- Sem acesso a rede, sistema de arquivos ou relógio; limite de memória e combustível (fuel) ou timeout por chamada.
- Checagem de integridade (`sha256`) e lista de extensões confiáveis por projeto **[DECIDIR: assinatura?]**.
- Extensão inválida não derruba o app: fica desativada, com diagnóstico no painel de Extensões e na CLI (`nova-cli extensions list|validate`).
- `.nrep` referencia `extensionId` + `symbology` + versão mínima. Se a extensão faltar, o relatório abre e mostra um placeholder com erro claro, sem perder dados.

## Camadas (Clean Architecture / DDD)

- `nova-domain`: `BarcodeSpec` (valor), `SymbologyRef`, regras de validação independentes de motor.
- `nova-application`: porta `BarcodeEncoder` (trait) e `ExtensionRegistry`; casos de uso: listar, validar e codificar.
- novo crate `nova-extensions` (adaptador): descoberta, manifesto, sandbox WASM, fontes.
- `nova-engine`: transforma a saída vetorial em Typst; circular é uma transformação geométrica aqui.
- desktop: painel de Extensões, toolbox dinâmica a partir de `contributes.symbologies` e propriedades geradas a partir do `inputSchema`.
