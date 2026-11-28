# Componentes de terceiros: barcodes e extensões

Dependências acrescentadas pelo recurso de barcodes (skill `nova-report/barcode`, RNF-BC-LIC-01).
As demais dependências do workspace seguem as licenças declaradas no `Cargo.lock` e no `package-lock.json`.

| Componente | Versão | Licença | Uso |
|---|---|---|---|
| wasmi | 1.1.0 | MIT OR Apache-2.0 | Sandbox dos codificadores. Já vinha no binário pelo `typst-library` 0.15.1 |
| ciborium | 0.2.2 | Apache-2.0 | CBOR da ABI do codificador |
| sha2 | 0.10.9 | MIT OR Apache-2.0 | Integridade `sha256` das extensões |
| semver | 1.0.28 | MIT OR Apache-2.0 | Versões e compatibilidade (`engines.novaReport`) |
| dirs | 6.0.0 | MIT OR Apache-2.0 | Pasta de dados do usuário (já usada pela CLI) |
| wat | 1.258.3 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | **Somente testes**: compila WAT para WASM |
| bwip-js | 4.11.4 | MIT | **Somente o mockup** (`docs/barcode/mockup`), via CDN |
| Zint (libzint) | 2.16.0 | BSD-3-Clause | Motor de barcodes, compilado em `tools/zint-wasm` e embutido (`crates/nova-extensions/builtin/nova.barcode-zint`, com LICENSE) |
| wasi-libc | 34 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | Ligada estaticamente ao WASM do Zint |
| compiler-rt builtins (wasi-runtimes) | 23.1.6 | Apache-2.0 WITH LLVM-exception | Ligado estaticamente ao WASM do Zint |
| rxing | 0.9.4 | Apache-2.0 | **Somente testes**: decodificação de ida e volta |
| typst-render | 0.15.1 | Apache-2.0 | **Somente testes**: rasteriza a página para decodificar |

Nenhum componente GPL (CLI ou Studio do Zint) é distribuído.
