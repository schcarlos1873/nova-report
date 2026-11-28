# Extensões do Nova Report

Extensões são pacotes **plug-and-play** que acrescentam simbologias de código de barras e
fontes ao designer, ao preview, à CLI e à exportação, sem recompilar o produto.
Especificação: `docs/barcode/SRS.md` (§3.6, §3.7 e §5).

## Onde colocar

Uma pasta por extensão, de preferência chamada `<id>-<versão>` (ex.: `nova.barcode-zint-1.0.0/`).
Pastas consultadas, em ordem de precedência:

1. `--extensions-dir <pasta>` (só na CLI);
2. `extensions/` ao lado do `.nrep` (projeto);
3. `<dados do usuário>/NovaReport/extensions` (macOS: `~/Library/Application Support/NovaReport`,
   Windows: `%APPDATA%\NovaReport`, Linux: `~/.local/share/NovaReport`), ou `$NOVA_REPORT_HOME/extensions`;
4. extensões embutidas no binário.

Se o mesmo `id` aparecer em mais de um lugar, vale a pasta de maior precedência e, dentro dela, a
maior versão. As outras cópias aparecem como **sobrepostas**. Uma cópia com erro não esconde as demais.

**Instalar** = copiar a pasta. **Atualizar** = trocar a pasta por outra versão e recarregar.
**Desativar** = painel de Extensões do desktop. A escolha fica em
`<dados do usuário>/NovaReport/extensions-settings.json`, que a CLI também respeita.

## Estrutura

```
nova.exemplo-1.0.0/
├── extension.json   # manifesto (obrigatório) — schema: extensions/schema/extension.schema.json
├── encoder.wasm     # codificador (kind = wasm-encoder ou font-encoder)
├── LICENSE
├── README.md
├── fonts/           # opcional: fontes declaradas em contributes.fonts
└── samples/         # entradas válidas e inválidas para os testes
```

## Manifesto

Veja o schema em `schema/extension.schema.json` e o exemplo `nova.test-binary-1.0.0/extension.json`.
Campos principais: `id` (`publicador.nome`), `version` (semver), `license` (SPDX),
`engines.novaReport` (faixa semver), `engines.extensionApi` (`"1"`), `kind`, `main`,
`integrity` (`sha256-<base64>` do `main`) e `contributes.symbologies`/`contributes.fonts`.

Para calcular o `integrity`:

```sh
echo "sha256-$(openssl dgst -sha256 -binary encoder.wasm | base64)"
```

## Codificador (ABI v1)

O WASM segue o protocolo de plugins do Typst (`wasm-minimal-protocol`). O mesmo arquivo funciona
como extensão do Nova Report e como plugin Typst.

- Importações permitidas: **somente** `typst_env.wasm_minimal_protocol_write_args_to_buffer(ptr)` e
  `typst_env.wasm_minimal_protocol_send_result_to_host(ptr, len)`. Sem WASI, rede, arquivos ou relógio:
  qualquer outra importação reprova a extensão na carga.
- O módulo exporta `memory` e a função `exports.encode` (padrão `encode`), com assinatura
  `(len_opcoes: i32, len_dados: i32) -> i32`.
- Entrada 1: opções em CBOR, `{ symbology: <engineSymbology>, ...opções }`. Entrada 2: os dados.
- Retorno `0`: resultado em CBOR, `{ width, height, rectangles, hexagons, circles, strings }`.
- Retorno diferente de `0`: CBOR `{ code, message, position? }` (`INVALID_CHAR`, `INVALID_CHECK_DIGIT`,
  `TOO_LONG`, `INVALID_OPTION`, `UNSUPPORTED`) ou texto UTF-8.
- Limites por chamada: combustível (≈ instruções) e 64 MiB de memória. Ao estourar, o host devolve
  `TIMEOUT` ou `OUT_OF_MEMORY`. Cada chamada usa uma instância nova.

## Validar

```sh
nova-report extensions validate extensions/nova.test-binary-1.0.0     # código de saída 3 se inválida
nova-report extensions list [--json] [--extensions-dir <pasta>] [--no-user-extensions]
```

Uma extensão inválida nunca derruba o app: ela fica com estado **com erro** e um diagnóstico com a causa e o arquivo.

## Extensões neste repositório

| Pasta | Situação |
|---|---|
| `nova.test-binary-1.0.0` | **Teste.** Codificador mínimo da ABI v1 (não é uma simbologia real), escrito em WAT |
| `nova.barcode-zint` | Planejada (fase 5/7): Zint 2.16 em WASM, embutida no binário (D-08) |

## Licenças

Cada extensão declara a sua licença em `license` e traz o arquivo `LICENSE`. Fontes e motores
comerciais não são redistribuídos neste repositório.
