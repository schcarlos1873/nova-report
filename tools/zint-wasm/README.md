# Zint em WASM (extensão embutida `nova.barcode-zint`)

Compila a **libzint 2.16.0** (BSD-3-Clause) para WebAssembly, com a interface de extensão do
Nova Report: ABI v1 = `wasm-minimal-protocol` do Typst (`docs/barcode/SRS.md` §5.3, D-02 e D-16).

```sh
brew install wasi-libc wasi-runtimes lld   # uma vez
tools/zint-wasm/build.sh
```

O script:

1. baixa `zint-2.16.0.tar.gz` do GitHub para `.cache/` e confere o sha256 fixado;
2. compila só os codificadores e a saída vetorial. Os formatos de arquivo (PNG, SVG, EPS, EMF...)
   ficam de fora, e `stubs.c` substitui o que restou, para não gerar importações WASI;
3. liga com wasm-ld (`--gc-sections`, `--strip-all`) e grava
   `crates/nova-extensions/builtin/nova.barcode-zint/encoder.wasm`;
4. imprime o `integrity`, que deve ser copiado para o `extension.json` ao lado.
   O teste `zint::builtin_zint_is_active_with_matching_integrity` confere.

O módulo resultante só importa `typst_env.wasm_minimal_protocol_*` e exporta `memory` e `encode`.
O build é determinístico para o mesmo toolchain: dois builds seguidos geram o mesmo sha256.

| Arquivo | Papel |
|---|---|
| `glue.c` | Implementa `encode`: CBOR de opções → `zint_symbol` → `ZBarcode_Encode_and_Buffer_Vector` → CBOR do plot (1 unidade = 1 módulo) ou erro `{code, message}` |
| `stubs.c` | Saídas em arquivo e chamadas WASI da libc como funções inertes (sem rede, arquivos nem relógio) |
| `build.sh` | Versão, hash, fontes compiladas e flags |

## Opções aceitas (chaves do CBOR)

`symbology` (nome `BARCODE_*` sem prefixo, ex.: `CODE128`, `QRCODE`, `DATAMATRIX`), `height`,
`scale`, `whitespace-width`, `whitespace-height`, `border-width`, `option-1..3`, `show-hrt`,
`input-mode` (`data`/`unicode`/`gs1`), `gs1-parens`, `escape`, `eci`, `primary`, `dot-size`,
`text-gap`, `guard-descent`, `quiet-zones`, `no-quiet-zones`, `dotty`, `bind`, `bind-top`, `box`.
Uma chave desconhecida devolve `INVALID_OPTION`, nunca é ignorada em silêncio.

## Toolchain usado (2026-11-28)

Apple clang 21.0.0, wasi-libc 34, wasi-runtimes 23.1.6 e lld 23.1.6 (Homebrew).
Mudar o toolchain pode mudar o binário. Nesse caso, atualize o `integrity` e confira os golden files.

## Atualizar o Zint

1. Troque `ZINT_VERSION` e `ZINT_SHA256` no `build.sh`.
2. Rode o build e atualize o `integrity`.
3. Rode `cargo test -p nova-extensions --test zint` e `cargo test -p nova-engine --test barcode`.
   Se os golden mudarem por causa do motor, revise e regrave com `NOVA_UPDATE_GOLDEN=1`.
