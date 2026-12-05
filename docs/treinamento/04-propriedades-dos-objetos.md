# 3. Propriedades dos objetos e do relatório

Este capítulo explica as opções que aparecem no painel **Propriedades** do Nova Report. O painel muda conforme a seleção: um objeto, vários objetos, uma banda ou o relatório inteiro.

Os nomes exibidos podem variar com o idioma e a versão do aplicativo. Algumas opções só aparecem para determinados tipos de objeto ou quando outro recurso está habilitado.

## Como usar o painel

1. Selecione um objeto na página do designer para editar suas propriedades.
2. Selecione uma banda para configurar a banda.
3. Clique em uma área vazia do designer para acessar as propriedades do relatório.
4. Altere uma opção e confira o resultado na página ou na pré-visualização.

Uma alteração de propriedade afeta somente a seleção atual. Para objetos de tipos diferentes, a edição em lote mostra apenas as propriedades que podem ser compartilhadas.

## Propriedades comuns dos objetos

### Posição e tamanho

| Propriedade | O que controla | Como escolher |
|---|---|---|
| **X** | Distância horizontal do objeto em relação à margem esquerda da área de conteúdo da banda. | Aumente para mover para a direita. |
| **Y** | Distância vertical em relação ao topo da banda. | Aumente para mover para baixo. |
| **Largura** | Espaço horizontal ocupado pelo objeto. | Reserve espaço suficiente para o conteúdo e mantenha-o dentro da largura imprimível. |
| **Altura** | Espaço vertical ocupado pelo objeto. | Considere o tamanho do texto, da imagem ou do símbolo e possíveis quebras de página. |

As medidas são apresentadas em milímetros. Em bandas repetidas, como **Detalhe**, o valor Y é relativo ao início daquela banda em cada registro, não ao topo físico de toda a página.

### Texto e tipografia

Estas opções aparecem em objetos que contêm texto, como **Texto**, **Expressão**, tabela e matriz:

| Propriedade | O que controla |
|---|---|
| **Fonte** | Família tipográfica usada para desenhar o texto. Prefira uma fonte disponível no ambiente em que o relatório será visualizado ou exportado. |
| **Tamanho (pt)** | Tamanho da letra em pontos. Aumentar melhora a leitura, mas pode exigir mais largura ou altura. |
| **Cor** | Cor das letras. Confira o contraste com o fundo e a impressão. |
| **Negrito** | Destaca o texto com traços mais pesados. |
| **Itálico** | Inclina os caracteres para dar ênfase. |
| **Sublinhado** | Desenha uma linha sob o texto. |
| **Alinhamento** | Alinha horizontalmente à esquerda, ao centro, à direita ou justificado. |
| **Alinhamento vertical** | Posiciona o texto no topo, no meio ou na base da caixa. |
| **Pode crescer (quebra de linha)** | Permite que um texto longo ocupe mais altura e quebre em linhas, em vez de ficar preso à altura original. Use quando o conteúdo tiver comprimento variável; confira como isso afeta o espaço da página. |

### Aparência

| Propriedade | O que controla |
|---|---|
| **Fundo** | Cor de preenchimento atrás do conteúdo. Deixe sem cor quando quiser que a página apareça através do objeto. |
| **Borda (pt)** | Espessura da borda. Zero remove o contorno. |
| **Cor da borda** | Cor do contorno. |
| **Espaçamento (mm)** | Espaço interno entre o limite do objeto e o conteúdo. Mais espaçamento deixa o texto respirar, mas reduz a área útil interna. |

O fundo, a borda e o espaçamento pertencem à aparência do objeto. Para uma linha, a espessura e a cor do traço fazem parte do estilo visual.

### Comportamento condicional

| Propriedade | O que controla |
|---|---|
| **Visível quando** | Expressão lógica que decide se o objeto aparece. Se estiver em branco, o objeto permanece sempre visível. |
| **Cor do texto (expr.)** | Expressão que escolhe dinamicamente a cor do texto, por exemplo, para destacar valores fora de uma condição. Em branco, é usada a cor fixa da propriedade **Cor**. |
| **Cor de fundo (expr.)** | Expressão que escolhe dinamicamente o fundo. Em branco, é usado o fundo fixo configurado em **Aparência**. |

As propriedades condicionais usam o editor de expressões do Nova Report. A expressão precisa ser válida e retornar um resultado compatível com a opção. Confira o resultado com diferentes valores de dados na pré-visualização.

## Propriedades específicas por tipo

### Texto

- **Texto:** conteúdo fixo, como títulos, rótulos, instruções ou observações. Para conteúdo que muda por registro, prefira uma expressão.
- **Fonte, tamanho, cor e estilo:** controlam a tipografia descrita acima.
- **Alinhamento e alinhamento vertical:** posicionam o texto dentro da caixa.
- **Pode crescer:** útil para observações ou descrições cujo comprimento muda.
- **Aparência e comportamento condicional:** permitem definir fundo, borda, espaçamento e exibição conforme os dados.

### Expressão

- **Expressão:** determina o valor exibido. Pode referenciar campos e parâmetros, combinar textos ou calcular um resultado usando recursos disponíveis no editor.
- **Formato:** controla como o valor é apresentado, por exemplo, como número, data, moeda ou percentual, quando esse formato estiver disponível. A formatação muda a apresentação, não o valor armazenado na fonte.
- **Tipografia:** controla a aparência do resultado renderizado.
- **Pode crescer:** permite quebra de linha quando o resultado for texto longo.
- **Condições:** podem ocultar o objeto ou alterar as cores conforme o resultado.

Se o objeto estiver vazio ou apresentar erro, abra o editor para conferir os campos disponíveis e valide a expressão.

### Imagem

- **Imagem do relatório:** escolhe uma imagem cadastrada nos recursos do relatório. Essa opção ajuda a manter imagens do documento organizadas junto ao relatório.
- **Origem:** indica a imagem a carregar. Pode ser uma imagem do relatório ou uma origem direta aceita pelo aplicativo. Para imagens externas ao relatório, confirme que estarão acessíveis quando o documento for aberto ou exportado.
- **Ajuste:**
  - **conter (contain):** mostra a imagem inteira dentro da caixa, preservando as proporções; pode sobrar espaço.
  - **cobrir (cover):** preenche a caixa preservando as proporções; partes da imagem podem ser cortadas.
  - **esticar (stretch):** ocupa toda a caixa, mas pode distorcer a imagem.
- **Posição e tamanho:** definem a caixa em que a imagem será desenhada.
- **Visível quando:** permite mostrar a imagem somente quando uma condição for atendida.

Confira logotipos e imagens na pré-visualização e na exportação, especialmente se a origem não estiver incorporada ao relatório.

### Linha

- **Direção:** define se a linha será horizontal, vertical ou diagonal. A direção também influencia sua geometria: por exemplo, uma linha horizontal usa a largura como extensão e não precisa de altura significativa.
- **Posição e tamanho:** definem o início e a extensão da linha.
- **Cor e espessura:** são controladas pelas propriedades de estilo, como **Cor** e **Borda (pt)**.

Use linhas para separar áreas ou destacar limites. Evite linhas muito claras ou finas se o relatório for impresso.

### Retângulo

- **Raio (mm):** arredonda os cantos. Zero produz cantos retos; valores maiores criam cantos mais arredondados.
- **Posição e tamanho:** definem a área desenhada.
- **Fundo, borda e cor da borda:** controlam o preenchimento e o contorno.
- **Visível quando:** permite exibir o retângulo sob uma condição.

O retângulo pode funcionar como destaque ou fundo visual. Confira a ordem e a posição em relação ao texto e às imagens colocadas na mesma área.

### Tabela

As propriedades detalhadas de uso da tabela também estão no capítulo [Criando relatórios e trabalhando com dados](02-dados-e-relatorios.md#tabela).

| Propriedade | O que controla |
|---|---|
| **Dados (query)** | Consulta cujos registros alimentam as linhas. Escolha uma consulta que contenha os campos usados nas colunas. |
| **Repetir cabeçalho** | Repete a linha de títulos quando a tabela continua em outra página. |
| **Fundo cabeçalho** | Cor de preenchimento da área dos títulos. |
| **Zebra** | Cor de fundo alternada entre as linhas de dados. Se estiver sem cor, as linhas não recebem essa alternância. |
| **Colunas** | Lista das colunas que compõem a tabela. |
| **Cabeçalho da coluna** | Texto apresentado no topo da coluna. |
| **Largura da coluna** | Espaço horizontal da coluna, em milímetros. O painel mostra a soma das larguras; compare-a com a área imprimível da página. |
| **Expressão da coluna** | Campo ou expressão avaliada para cada registro e apresentada naquela coluna. |
| **Alinhamento da coluna** | Alinha horizontalmente o conteúdo da coluna. À esquerda é comum para texto; à direita costuma facilitar a leitura de números. |
| **Formato da coluna** | Apresenta datas e números no formato escolhido, quando aplicável. |
| **Rodapé da coluna** | Expressão opcional exibida após as linhas da tabela, normalmente usada para um total ou resumo. Deve ser compatível com os dados da coluna. |
| **+ Coluna / Remover coluna** | Acrescenta uma coluna ou remove a coluna correspondente. |

Ao adicionar uma coluna, substitua o cabeçalho e o campo de exemplo pelos dados corretos. Depois confira largura, valores e rodapé na pré-visualização.

### Matriz

As propriedades detalhadas de uso da matriz também estão no capítulo [Criando relatórios e trabalhando com dados](02-dados-e-relatorios.md#matriz).

#### Fonte e apresentação

| Propriedade | O que controla |
|---|---|
| **Dados (query)** | Consulta que fornece os campos para grupos e medidas. |
| **Repetir cabeçalho** | Repete os cabeçalhos da matriz quando ela continua em outra página. |
| **Fundo cabeçalho** | Cor dos cabeçalhos de linha/coluna. |
| **Fundo totais** | Cor das linhas ou células de subtotal e total. |
| **Larg. cab. linha (mm)** | Largura reservada aos cabeçalhos das linhas. Aumente para rótulos longos; reduza se a matriz estiver ocupando muito espaço horizontal. |
| **Máx. colunas** | Limite de colunas dinâmicas. Protege a legibilidade e evita uma matriz excessivamente larga. Colunas que excederem o limite são omitidas com aviso. |
| **Canto** | Texto da célula do canto superior esquerdo, onde se encontram os títulos dos grupos de linha e coluna. |
| **Célula vazia** | Texto mostrado quando um cruzamento de grupos não tem registros. Em branco, a célula fica vazia; isso não equivale automaticamente a zero. |
| **Rótulo de nulo** | Texto usado para identificar um valor ausente em um grupo, como “(vazio)”. |

#### Grupos de linha e de coluna

Cada grupo define um nível de organização:

- **Nome:** identificador interno do grupo no relatório. Use nomes distintos e significativos para facilitar a configuração.
- **Agrupar por:** campo ou expressão cujo resultado cria as categorias. Por exemplo, um campo de região agrupa os registros por região.
- **Rótulo:** título amigável mostrado para o grupo de linha. Se não for informado, o aplicativo pode usar o nome do grupo. Este campo é apresentado para grupos de linha.
- **Ordem crescente/decrescente:** ordena as categorias daquele nível. Para texto, a ordem é alfabética; para números e datas, segue o valor.
- **Total:** habilita a linha ou coluna de subtotal para aquele nível.
- **Rótulo do total:** texto usado para identificar o subtotal; ajuda a diferenciar “Subtotal” de “Total geral”.
- **↑ / ↓:** move o grupo para fora ou para dentro da hierarquia. A ordem é **externo → interno**: o grupo externo reúne os valores e os grupos internos detalham cada conjunto.
- **+ Grupo / Remover grupo:** acrescenta um nível ou remove aquele nível.

Os grupos de coluna criam cabeçalhos que se expandem para cada categoria. Muitos valores únicos no eixo de coluna podem exceder a largura disponível; aplique filtros ou escolha um campo com menos categorias.

#### Valores da matriz

Cada valor é uma medida calculada para o cruzamento de grupos:

- **Legenda:** texto exibido para identificar a medida, como “Quantidade” ou “Valor”.
- **Expressão:** campo ou expressão de origem dos dados resumidos.
- **Agregação:**
  - **Soma:** adiciona os valores numéricos.
  - **Média:** calcula a média.
  - **Mínimo / Máximo:** retorna o menor ou o maior valor.
  - **Contagem:** conta os valores considerados pela medida.
  - **Contagem distinta:** conta quantos valores diferentes existem.
- **Formato:** controla a exibição de datas e números, quando aplicável.
- **Alinhamento:** posiciona horizontalmente o valor. Números costumam ficar mais fáceis de comparar quando alinhados à direita.
- **Largura:** espaço reservado à medida, em milímetros.
- **+ Valor / Remover valor:** adiciona uma medida ou remove a medida correspondente.

Escolha a agregação pelo significado do dado. Por exemplo, somar valores monetários costuma fazer sentido; somar códigos de identificação, normalmente não.

### Gráfico

Use **+ Grupo** para acrescentar níveis internos de categoria ou de série, e **+ Valor** para acrescentar medidas. Cada valor tem um campo, uma agregação e um rótulo de legenda. O **Filtro de registros do gráfico** aceita uma condição verdadeira ou falsa e restringe apenas os registros daquele gráfico, antes da agregação.

**Campo de categoria** identifica os grupos; **Campo de série** subdivide cada grupo, por exemplo por região. **Campo de valor** fornece os dados para a **Agregação**: use soma para faturamento ou média para valor médio de uma venda. Os títulos dos eixos descrevem as categorias e a unidade de medida. A legenda identifica as cores e **Mostrar valores** escreve o resultado em cada ponto. Veja o [exemplo de configuração](02-dados-e-relatorios.md#gráfico).

### Código de barras

As propriedades detalhadas do código de barras também estão no capítulo [Criando relatórios e trabalhando com dados](02-dados-e-relatorios.md#imagens-e-códigos-de-barras).

| Propriedade | O que controla |
|---|---|
| **Simbologia** | Padrão que transforma o valor em barras ou outro símbolo codificado. A simbologia deve ser compatível com o tipo de dado e o leitor usado. A lista depende das extensões disponíveis; opções experimentais precisam de testes adicionais. |
| **Dados — Texto fixo** | Codifica o mesmo texto em todas as ocorrências do objeto. |
| **Dados — Campo / expressão** | Avalia um campo ou expressão para que cada registro possa gerar um valor diferente. |
| **Validação** | Informa se a combinação de simbologia, valor e opções é válida. Quando o valor é de exemplo, a validação não garante que todos os valores reais serão aceitos. |
| **Texto legível (HRT)** | Mostra o conteúdo em caracteres além do símbolo, quando suportado pela simbologia. |
| **Posição** | Coloca o texto legível acima ou abaixo do símbolo. |
| **Tamanho (pt)** | Define o tamanho do texto legível. Zero permite que o tamanho seja proporcional ao símbolo. |
| **Fonte** | Família tipográfica usada no texto legível. A opção padrão pode ser suficiente para a maioria das etiquetas. |
| **Texto alternativo (expressão)** | Texto humano opcional associado à apresentação do código. Em branco, o conteúdo codificado é usado como alternativa. Não altera o valor codificado. |
| **Modo de tamanho — Por módulo (X)** | Define a largura do módulo mais estreito, em milímetros; a largura total é derivada da simbologia e do conteúdo. Respeite o mínimo informado pelo Nova Report. |
| **Modo de tamanho — Ajustar à caixa** | Ajusta o símbolo à área disponível, preservando a proporção. |
| **Modo de tamanho — Esticar** | Preenche a caixa esticando o símbolo. Pode distorcer as proporções e prejudicar a leitura; use somente após testar o scanner. |
| **Rotação** | Gira o símbolo em 0°, 90°, 180° ou 270°. Considere a orientação de leitura do equipamento. |
| **Layout linear/circular** | Algumas simbologias oferecem layout circular experimental. Esse controle só aparece quando a simbologia é compatível. |
| **Raio interno / externo** | No layout circular, controla os limites interno e externo da faixa codificada. |
| **Ângulo inicial** | No layout circular, define o ponto angular em que o símbolo começa. |
| **Opções de [simbologia]** | Controles específicos definidos pela extensão da simbologia. Podem ser opções booleanas, listas ou valores numéricos/textuais. O botão de retorno restaura o padrão da extensão. |
| **Barras** | Cor do símbolo. |
| **Fundo** | Cor atrás do símbolo. Alto contraste entre barras e fundo facilita a leitura. |

As opções específicas variam entre simbologias. Não use um símbolo em produção apenas porque a validação passou: confira o valor real, imprima uma amostra e faça a leitura com o equipamento do processo.

## Propriedades de bandas

Selecione uma banda — por exemplo, **Detalhe**, **Cabeçalho de grupo** ou **Rodapé de grupo** — para configurar:

| Propriedade | O que controla |
|---|---|
| **Altura (mm)** | Altura reservada à banda em cada ocorrência. Se for pequena, objetos podem ficar cortados; se for grande, pode haver espaço em branco. |
| **Dados (query)** | Na banda **Detalhe**, escolhe a consulta cujos registros determinam a repetição da banda. |
| **Grupo** | Em cabeçalhos e rodapés de grupo, escolhe a definição de grupo à qual a banda pertence. |
| **Manter junto** | Tenta manter a banda como uma unidade na paginação, evitando separá-la entre páginas quando possível. |
| **Quebra de página após** | Inicia uma nova página depois da banda. Use com cuidado para não criar páginas vazias ou quebras inesperadas. |
| **Visível quando** | Condição que decide se a banda aparece. Em branco, ela permanece sempre visível. |
| **Excluir banda** | Remove a banda e todos os objetos que estão dentro dela. O aplicativo pede confirmação quando existem objetos. |

As bandas de grupo precisam estar ligadas a grupos configurados nos dados do relatório. A disponibilidade e a repetição dependem da função da banda e dos registros.

## Propriedades do relatório e da página

Clique em uma área vazia do designer para configurar o relatório:

### Identificação e idioma

- **Título:** nome apresentado para identificar o relatório.
- **Descrição:** resumo opcional do conteúdo ou da finalidade.
- **Autor:** responsável indicado nos metadados.
- **Localidade:** influencia convenções regionais de apresentação, como números e datas, quando aplicável. Escolha a localidade adequada ao público do relatório.

### Página

| Propriedade | O que controla |
|---|---|
| **Papel** | Tamanho de página, como A4, A3, A5, Letter, Legal ou personalizado. |
| **Orientação** | Retrato (página mais alta que larga) ou paisagem (mais larga que alta). Matrizes e tabelas extensas podem se beneficiar de paisagem. |
| **Largura / Altura (mm)** | Dimensões da página quando o papel é personalizado. |
| **Margens superior, inferior, esquerda e direita (mm)** | Espaço reservado nas bordas, fora da área de conteúdo. Margens maiores reduzem a área imprimível. |
| **Área útil** | Indicador calculado pelo Nova Report a partir do tamanho do papel e das margens. Use-o para verificar se a soma das larguras de tabelas e matrizes cabe na página. |

Ao mudar papel, orientação ou margens, reveja a posição dos objetos e a paginação na pré-visualização.

## Seleção de vários objetos

Quando vários objetos estão selecionados, o painel oferece operações de alinhamento e distribuição, além de propriedades comuns:

- **Esquerda / Direita / Topo / Base:** alinha os objetos pela borda indicada.
- **Mesma largura / Mesma altura:** padroniza as dimensões dos objetos selecionados.
- **Distribuir / Distribuir vert.:** distribui o espaço entre três ou mais objetos na horizontal ou na vertical.
- **Posição e tamanho:** altera a propriedade geométrica comum nos objetos selecionados.
- **Texto e aparência:** permite aplicar uma mesma fonte, estilo, alinhamento, fundo, borda ou espaçamento a objetos compatíveis.

Se aparecer **—** em um campo, os valores dos objetos selecionados são diferentes. Alterar esse campo aplica o novo valor aos objetos compatíveis da seleção; os demais campos não são alterados.

## Revisão final

Antes de considerar o relatório pronto:

1. confira o tipo e o conteúdo de cada objeto;
2. verifique se as caixas comportam os textos e valores;
3. confira condições de visibilidade e cores;
4. examine a paginação, os totais e os filtros;
5. valide o resultado na pré-visualização e no formato exportado que será usado.
