---
name: nova-report-barcode-08-qualidade-verificacao
description: Garantir qualidade, legibilidade e regressão do recurso de barcodes — decodificação do PDF final, dimensões e zona de silêncio conforme ISO/IEC 15416/15415, segurança das extensões, desempenho e paridade desktop/CLI.
---

# Fase 8: Qualidade e verificação

## Escopo
- Suíte automatizada: rasterizar o PDF final em DPI conhecido e decodificar todos os símbolos, comparando com os dados de origem.
- Checagens geométricas: X-dimension mínima, altura, zona de silêncio e razão largo/estreito, conforme a norma; avisos quando violadas.
- Orientação de verificação física: grau ISO/IEC 15416/15415 requer verificador calibrado. Documentar o procedimento; não alegar grau sem medição.
- Segurança: fuzzing do parser do manifesto e das entradas do codificador; extensão maliciosa (loop, memória) contida.
- Desempenho: relatório de 1.000+ etiquetas, com os tempos registrados.
- Regressão: `.nrep` existentes em `examples/` continuam renderizando de forma idêntica.
- Fontes próprias (fase 10): ida e volta, paridade com o modo vetorial, hash determinístico, XLSX no Excel e no LibreOffice.
- Acessibilidade das novas telas.

## Entregável
`docs/barcode/CONFORMIDADE.md` (matriz simbologia × teste × resultado) e relatório de qualidade.
