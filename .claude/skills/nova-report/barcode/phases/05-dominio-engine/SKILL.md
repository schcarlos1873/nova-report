---
name: nova-report-barcode-05-dominio-engine
description: Adicionar o elemento Barcode ao domínio `.nrep`, à validação, ao processamento de bandas e à transpilação Typst com saída vetorial determinística, incluindo HRT, rotação e modo circular.
---

# Fase 5: Domínio e engine

## Escopo
1. `ElementKind::Barcode(BarcodeSpec)` em `crates/nova-domain/src/report/element.rs`: `extension_id`, `symbology`, `value` (literal, campo ou expressão Rhai), `options` (mapa validado pelo `inputSchema`), `hrt`, `rotation`, `layout` (`linear` | `circular` + parâmetros), `module_width`, `height`, `quiet_zone`, cores.
2. Compatibilidade `.nrep`: campo novo e opcional; definir a versão do schema e testar que `.nrep` antigos continuam abrindo. Elemento desconhecido em versão antiga: documentar o comportamento.
3. Validação (`validation.rs`): extensão ou simbologia inexistente, opções fora do schema, valor estático inválido.
4. Layout: avaliar o valor por linha ou registro; erros de codificação viram avisos de render com o contexto (linha, elemento), sem abortar o relatório inteiro, salvo política definida no SRS.
5. Transpiler: converter a saída vetorial em formas Typst (`rect`, `circle`, `polygon`), sem `eval` de string de usuário; HRT com fonte configurada; o modo circular é uma transformação geométrica dos módulos lineares.
6. Cache por `(extensão, versão, simbologia, valor, opções)`.

## Testes
Golden SVG e Typst por simbologia piloto (Code 128, QR, Data Matrix); escape seguro; rotação; circular; desempenho em relatório de 1.000 símbolos; CLI e preview com saídas idênticas.
