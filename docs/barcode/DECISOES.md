# Barcodes: registro de decisões

Registro das decisões do usuário sobre o recurso de barcodes (skill `nova-report/barcode`). Cada linha cita a pergunta de origem e o documento afetado.

| ID | Data | Pergunta | Decisão do usuário | Consequência |
|---|---|---|---|---|
| D-01 | 2026-11-28 | P1 (PESQUISA §3.3): nome de "Standard 2 of 5" | "usar `Standard 2 of 5`" | A toolbox expõe "Standard 2 of 5" como item próprio. A codificação adotada está no SRS (SIM-2OF5-STD) e o mapeamento para o motor foi resolvido em D-05 |
| D-02 | 2026-11-28 | P2 (PESQUISA §4.3): runtime | Aprovado: `wasmi` 1.1 executado direto pela engine; ABI v1 = `wasm-minimal-protocol` do Typst | RNF-BC-SEG-*, contrato ABI (SRS §5.3) |
| D-03 | 2026-11-28 | P3 (PESQUISA §7): critério para simbologias sem decodificador Rust | Aceito: teste diferencial contra a BWIPP + golden file substitui a ida e volta nesses casos | Matriz de simbologias (SRS §6), critério `DIF` |
| D-04 | 2026-11-28 | P4 (PESQUISA §3.4): circulares | "Vamos implementar para testar" | Modo circular entra no escopo como **experimental**; a aceitação final depende de teste com leitor físico (RF-BC-ROT-03) |
| D-05 | 2026-11-28 | SRS D-1a: codificação do "Standard 2 of 5" | Aprovada a proposta: `C25Standard` do Zint (= Matrix 2 of 5); "Matrix 2 of 5" é sinônimo; "Industrial 2 of 5" é item separado | SRS §6 SIM-2OF5-STD |
| D-06 | 2026-11-28 | SRS D-2: postais e extras do Zint | Aprovada a proposta: ficam fora da 1ª entrega, ocultos por padrão | SRS §6 SIM-POSTAL |
| D-07 | 2026-11-28 | SRS D-3: Code 93i, NEC, COOP, Anker | Aprovada a proposta: fora desta entrega | SRS §8.1 |
| D-08 | 2026-11-28 | SRS D-4: o que vem embutido | Aprovada a proposta: a extensão Zint inteira (≈ 820 KB) | RF-BC-EXT-11 |
| D-09 | 2026-11-28 | SRS D-5: `schemaVersion` | **Ajuste do usuário:** "não usar versão, fazer upgrade das versões antigas". O `schemaVersion` não muda; documentos antigos são atualizados na leitura; instalações antigas do app devem ser atualizadas | RNF-BC-CMP-01, R-01, §5.1 |
| D-10 | 2026-11-28 | SRS D-6: confiança em extensões | Aprovada a proposta: lista de `sha256` permitidos por estação; assinatura depois | RF-BC-EXT-10 |
| D-11 | 2026-11-28 | SRS D-7: paridade fonte × vetor | Aprovada a proposta: ≤ 2 % na largura total | RF-BC-OWN-04 |
| D-12 | 2026-11-28 | SRS D-8: licença das fontes próprias | Aprovada a proposta: OFL-1.1 | RF-BC-OWN-06 |
| D-13 | 2026-11-28 | SRS D-9: valor fixo sem aspas | Aprovada a proposta: `valueKind: "text" \| "expression"`, padrão `text` | §5.1 |
| D-14 | 2026-11-28 | Gate da fase 2 | **SRS aprovado** (D-05 a D-13) | Libera a fase 3 |
| D-15 | 2026-11-28 | Gate da fase 3 | **Mockup aprovado** ("mockup aprovado"), sem ajustes; as 4 perguntas de UX ficam com o que o mockup mostra | Libera as fases 4 a 9 |
| D-16 | 2026-11-28 | Fase 5: origem do WASM do Zint | Compilar o Zint no repositório com versão fixada, usando wasi-libc/wasi-runtimes/lld do Homebrew (não usar o `.wasm` do tiaoma) | S-01 atendido; R-03 mitigado |
| D-17 | 2026-11-28 | Fase 10 (fontes de barcode próprias) | **Fora do escopo** por decisão do usuário. O PDF/preview usa o modo vetorial; se surgir barcode em XLSX, a proposta é imagem na célula (não fonte). Removem-se as dependências da fase 10 nas fases 8 (verificação das fontes) e 9 (XLSX com fonte) | RF-BC-OWN-01..06 suspensos; `render: "font"` continua aceito no `.nrep` com aviso |

## Pendentes

Nenhuma pendência do SRS. P5 a P8 da pesquisa foram resolvidas como D-07, D-06, D-08 e D-09.

## Gate das fases 2 e 3

| Gate | Status | Data |
|---|---|---|
| SRS (`SRS.md`) aprovado | ✅ aprovado (D-14) | 2026-11-28 |
| Mockup (`mockup/`) aprovado | ✅ aprovado (D-15) | 2026-11-28 |

## Decisões técnicas da implementação (sem gate do usuário)

| ID | Data | Fase | Decisão | Motivo |
|---|---|---|---|---|
| T-01 | 2026-11-28 | 4 | A porta `BarcodeEncoder` fica em `nova-domain::ports` (reexportada em `nova_application::ports`), não só em `nova-application` como dizia a fase 4 | A engine (camada abaixo da aplicação) precisa codificar durante o layout na fase 5, e `nova-engine` não pode depender de `nova-application` |
| T-02 | 2026-11-28 | 4 | `wasmi` como dependência direta com `default-features = false, features = ["std", "simd"]`, igual ao `typst-library` | Mesma versão e configuração do Typst: nenhum runtime novo no binário e `wasm_relaxed_simd(false)` disponível para determinismo |
| T-03 | 2026-11-28 | 4 | Combustível padrão provisório de 2·10⁹ por chamada | Calibrar na fase 5 com o Zint (≥ 10× o maior caso válido, RNF-BC-SEG-02) |
| T-04 | 2026-11-28 | 4 | `NOVA_REPORT_HOME` redefine `<dados do usuário>/NovaReport` | Testes, CI e instalações portáteis; desktop e CLI usam o mesmo valor |
| T-05 | 2026-11-28 | 4 | Fontes novas no desktop só entram após reiniciar o app | O `ReportCompiler` guarda o catálogo carregado na inicialização; recarga a quente fica para a fase 6 |
| T-06 | 2026-11-28 | 5 | Cola própria em C (`tools/zint-wasm/glue.c`) em vez do zint-wasi | Sem toolchain Rust→WASI nem `wasi-stub`; WASI eliminada por stubs locais; opções desconhecidas viram `INVALID_OPTION` |
| T-07 | 2026-11-28 | 5 | Combustível padrão 1,2·10¹⁰ (substitui T-03) | Medido: QR versão 40-L com 4.000 caracteres ≈ 1,03·10⁹; ≥ 10× de folga (RNF-BC-SEG-02) |
| T-08 | 2026-11-28 | 5 | Barras 1D ocupam a altura da caixa menos o HRT; largura pelo X (mm) exato | Comportamento usual de designers de etiqueta; o `height` do Zint é ignorado no layout |
| T-09 | 2026-11-28 | 5 | Valores fora de faixa que o Zint 2.16 ignora (ex.: QR `option-1: 9`) geram símbolo válido sem aviso | Comportamento do motor; a validação pelo `inputSchema` entra na fase 6 |
| T-10 | 2026-11-28 | 6 | Code 39 e Code 39 Full ASCII expostos na extensão Zint (sem recompilar o WASM). O Zint converte minúsculas para maiúsculas no Code 39 e mostra `*…*` no HRT | Pedido do usuário; comportamento do motor documentado em teste (`zint::code39_character_sets`) |
| T-11 | 2026-11-28 | 7 | Catálogo completo do SRS §6 suportado pelo Zint (59 simbologias) declarado em `tools/zint-wasm/manifest.py`, sem recompilar o WASM. `samples` do manifesto passa a ser o valor de amostra (canvas e testes). Fora: Anker, NEC, COOP, Code 93i e iQR (D-07), postais (D-06) e Tri-Optic (perfil com validação de formato ainda não implementado) | Pedido do usuário; teste `zint::every_declared_symbology_encodes_its_sample` (DEC para as 21 que o rxing lê; DIF contra a BWIPP pendente na fase 8) |

## Andamento das fases

| Fase | Status | Data | Observação |
|---|---|---|---|
| 1 Pesquisa | ✅ | 2026-11-28 | `PESQUISA.md` |
| 2 SRS | ✅ aprovado | 2026-11-28 | `SRS.md` v1.0 |
| 3 Mockup | ✅ aprovado | 2026-11-28 | `mockup/` |
| 4 Extensões e fontes | ✅ implementada, testes do loader verdes | 2026-11-28 | crate `nova-extensions`, extensão de teste `nova.test-binary`, CLI `extensions list/validate`, comandos Tauri; sem UI (fase 6) |
| 5 Domínio e engine | ✅ implementada, golden e ida e volta verdes | 2026-11-28 | Zint 2.16 compilado (D-16), `ElementKind::Barcode`, validação, layout com cache, transpiler vetorial, rotação, circular, placeholders, paridade CLI/preview; 1.000 etiquetas em 2,3 s (release) |
| 6 Designer UI | 🟡 parcial | 2026-11-28 | Feito: grupo "Códigos de barras" no Ribbon (atalhos + galeria com busca/categorias, clique ou arrastar), propriedades (simbologia, dados texto/expressão, HRT exibir/ocultar/posição/fonte/tamanho/texto alternativo, tamanho por X ou caixa, rotação, circular, cores, opções geradas do `inputSchema`, validação ao vivo), edição em lote, SVG real no canvas (`render_barcode_preview`), painel de Extensões. Pendente: instalar de pasta/.zip, seletor de fontes agrupado por origem, recarga de fontes sem reiniciar, testes de componentes |
