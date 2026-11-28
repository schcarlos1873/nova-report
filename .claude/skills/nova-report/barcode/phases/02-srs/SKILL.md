---
name: nova-report-barcode-02-srs
description: Redigir o SRS (Especificação de Requisitos de Software) do recurso de barcodes e extensões plug-and-play do Nova Report, rastreável às normas e à pesquisa da fase 1.
---

# Fase 2: SRS

## Entradas
`docs/barcode/PESQUISA.md`, `../../references/*`, `../../../report-builder/SKILL.md`. Se for útil, aproveitar a estrutura da skill `mes-srs-mockup`, adaptada a produto desktop (não a módulo MES).

## Estrutura do `docs/barcode/SRS.md` (baseada na ISO/IEC/IEEE 29148)
1. Introdução: propósito, escopo, glossário (módulo, X-dimension, zona de silêncio, HRT, ECC, AI, DI, FNC1), referências normativas.
2. Visão geral: atores (designer de relatório, autor de extensão, operador CLI, administrador), restrições (Tauri 2, typst 0.15, `.nrep`).
3. Requisitos funcionais, com IDs `RF-BC-xxx` e critério de aceite:
   - elemento Barcode no designer (inserir, vincular a campo, expressão ou parâmetro; propriedades comuns e específicas por simbologia);
   - validação em tempo de design e de render, com mensagens claras;
   - texto legível (HRT): posição, fonte, formatação;
   - rotação 0/90/180/270, modo circular para lineares;
   - GS1: AIs, FNC1, cálculo de verificadores;
   - extensões: descobrir, instalar (copiar pasta), habilitar/desabilitar, validar, atualizar; painel de Extensões; `nova-cli extensions`;
   - fontes: registrar `fonts/`, exibir no seletor, embutir no PDF;
   - fontes de barcode próprias (fase 10): simbologias, licença **[DECIDIR]**, modo de render `vector`/`font`, uso no XLSX e tolerância de paridade com o vetorial;
   - comportamento sem a extensão (placeholder e erro, sem perda de dados).
4. Requisitos não funcionais `RNF-BC-xxx`: fidelidade vetorial, determinismo, desempenho (ex.: tempo por símbolo e por página de 1.000 etiquetas, a medir), sandbox e segurança, acessibilidade, i18n pt-BR, compatibilidade `.nrep` (versão de schema e migração), licenças.
5. Contratos: esquema `.nrep` do elemento, `extension.json` (JSON Schema), ABI do codificador, comandos Tauri, CLI.
6. Matriz de simbologias: ID, norma, motor, onda de entrega (fase 7) e critério de verificação.
7. Matriz de rastreabilidade: requisito → norma ou decisão → teste.
8. Fora de escopo e riscos (iQR proprietário, fontes comerciais, impressoras térmicas e ZPL).

## Gate
Apresentar o SRS ao usuário e listar os itens **[DECIDIR]**. Registrar a aprovação em `docs/barcode/DECISOES.md`. Sem aprovação, não seguir para implementação.
