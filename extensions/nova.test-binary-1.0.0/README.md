# nova.test-binary (extensão de teste)

Extensão **mínima de teste** da ABI v1 do Nova Report. Não é uma simbologia real.

- Cada bit dos dados (MSB primeiro) vira um módulo: bit 1 = barra de 1 × 10 unidades.
- Dados acima de 32 bytes devolvem o erro estruturado `TOO_LONG`.
- `encoder.wat` é a fonte. `encoder.wasm` é gerado dela e conferido pelo teste
  `crates/nova-extensions/tests/test_extension.rs`. Para regenerar o WASM e o `integrity`:

```sh
NOVA_REGEN_TEST_EXTENSION=1 cargo test -p nova-extensions --test test_extension
```

Serve para exercitar, sem depender do Zint: descoberta, manifesto, integridade,
sandbox (wasmi), decodificação do plot e a paridade entre desktop e CLI.
