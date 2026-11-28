# Fontes

Fontes colocadas aqui ficam disponíveis no seletor de fontes, no preview, no PDF e na CLI,
sem instalar no sistema operacional.

## Onde colocar

Em ordem de precedência:

1. `fonts/` ao lado do `.nrep` (projeto);
2. `<dados do usuário>/NovaReport/fonts` (ou `$NOVA_REPORT_HOME/fonts`);
3. fontes declaradas em `contributes.fonts` das extensões ativas.

As fontes embutidas (Libertinus, New Computer Modern, DejaVu Sans Mono) vêm antes de todas, e as do
sistema por último. Uma fonte com a **mesma família e variante** de outra já carregada é ignorada com aviso.

Formatos aceitos: `.ttf`, `.otf`, `.ttc` e `.otc`, em até 4 níveis de subpastas (ex.: `fonts/ocr-b/OCRB.otf`).

## Licença

Coloque o arquivo de licença (`LICENSE*`, `OFL*` ou `COPYING*`) na pasta da fonte. Sem ele, a fonte é
carregada com o aviso "licença não informada". Fontes comerciais (ex.: IDAutomation) **não** devem ser
versionadas neste repositório: cada usuário coloca a sua cópia licenciada em `fonts/` do projeto ou
do usuário.

## PDF

As fontes usadas são embutidas no PDF (subconjunto) pelo Typst.

## Limitação atual (desktop)

O desktop carrega as fontes de `<dados do usuário>/NovaReport/fonts` e das extensões ao iniciar.
Fontes novas ou do `fonts/` do projeto só aparecem no designer depois de **reiniciar o app**. A CLI
sempre lê as pastas a cada execução.
