---
name: nova-report-barcode-04-extensoes-fontes
description: Implementar a infraestrutura plug-and-play — diretórios `extensions/` e `fonts/`, manifesto `extension.json`, descoberta, validação, sandbox WASM, registro de simbologias e fontes — compartilhada por desktop, preview e CLI.
---

# Fase 4: Extensões e fontes

**Pré-requisito:** SRS e mockup aprovados (`docs/barcode/DECISOES.md`).

## Escopo
1. Criar `extensions/README.md` e `fonts/README.md` (como instalar e criar, estrutura, licença).
2. JSON Schema do `extension.json` (versionado, `extensionApi: 1`), conforme `../../references/arquitetura-extensoes.md` e o SRS.
3. Novo crate `crates/nova-extensions` (adaptador):
   - descoberta nos locais de busca, na ordem definida no SRS;
   - parse e validação do manifesto, checagem de `engines` e `integrity`;
   - runtime WASM escolhido na fase 1, com limites de memória e tempo, sem WASI de rede ou arquivos;
   - `ExtensionRegistry` com diagnósticos por extensão.
4. Porta `BarcodeEncoder` (trait) em `nova-application`; o adaptador a implementa.
5. Fontes: estender `FontLibrary` (`crates/nova-engine/src/render/world.rs`) para carregar `fonts/` e as fontes de extensões; expor a lista ao seletor do designer.
6. Comandos Tauri (`list_extensions`, `validate_extension`, `set_extension_enabled`) e CLI (`nova-cli extensions list|validate`, opção `--extensions-dir`).
7. Uma extensão de teste mínima em `extensions/` (ex.: codificador trivial) para exercitar o caminho completo.

## Testes
Manifesto válido e inválido; versão incompatível; integridade divergente; WASM que estoura memória ou tempo; extensão ausente; fontes duplicadas; mesma lista no desktop e na CLI.
