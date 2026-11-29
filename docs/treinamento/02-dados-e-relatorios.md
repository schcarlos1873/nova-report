# 2. Criando relatórios e trabalhando com dados

## Fontes de dados e consultas

Um relatório pode usar uma ou mais fontes de dados e consultas. A fonte indica de onde vêm as informações; a consulta seleciona os dados que o relatório vai apresentar.

![Painel de dados](../screenshots/04-dados.png)

Fluxo de trabalho recomendado:

1. Abra a área **Dados** ou **Conexões**.
2. Selecione uma conexão existente ou configure uma conforme as orientações da sua organização.
3. Escolha ou crie uma consulta.
4. Execute a consulta para conferir se ela retorna os dados esperados.
5. Confira os nomes e tipos dos campos antes de usá-los no relatório.

![Resultado de uma consulta](../screenshots/05-consulta.png)

Se uma conexão não estiver disponível, peça ajuda ao administrador responsável. Não compartilhe senhas em documentos ou mensagens; use os recursos de conexão aprovados pela organização.

## Campos e expressões

Os campos retornados pela consulta podem ser usados em textos, tabelas, matrizes e outros elementos. Uma expressão permite apresentar um valor calculado ou formatado, por exemplo, um texto que combina um rótulo e uma data.

O editor de expressões ajuda a localizar campos, parâmetros e funções disponíveis. Se uma expressão apresentar erro, confira:

- se o campo existe na consulta;
- se o nome está escrito corretamente;
- se a operação combina com o tipo de dado;
- se a pré-visualização foi atualizada após mudanças na consulta.

## Parâmetros e filtros

Parâmetros permitem que quem abre o relatório escolha valores, como datas, categorias ou identificadores. Eles podem ter um valor inicial e, quando configurados, uma lista de opções.

Algumas listas dependem da escolha feita em outro filtro. Por exemplo, a seleção de uma região pode limitar as opções de clientes.

Na pré-visualização:

1. Informe ou selecione os valores dos parâmetros.
2. Use **Aplicar** para atualizar o relatório.
3. Confira se os dados exibidos correspondem aos filtros.

Parâmetros obrigatórios precisam receber um valor. Se uma lista estiver vazia, confirme primeiro os filtros dos quais ela depende.

## Agrupar registros

O agrupamento organiza registros relacionados, como pedidos por região e cliente. Um relatório pode mostrar cabeçalhos e rodapés de grupo e subtotais.

Para que os grupos funcionem corretamente, os dados precisam estar organizados de forma compatível com os campos de agrupamento. Se um subtotal parecer dividido ou repetido, peça para revisar a ordenação dos dados ou a configuração do grupo.

## Tabela

Use uma tabela quando quiser apresentar registros em linhas e colunas.

### Quando usar

Escolha uma tabela para mostrar uma lista detalhada, em que cada linha representa um registro: pedidos, produtos, inspeções, bobinas ou lançamentos.

### Como configurar

1. Insira uma **Tabela** no relatório e selecione-a no designer.
2. Em **Dados (query)**, escolha a consulta que contém os registros.
3. Em **Colunas**, configure cada coluna:
   - **Cabeçalho:** o texto mostrado no topo da coluna.
   - **Expressão/campo:** o dado que será mostrado em cada linha. Use o editor para selecionar campos da consulta.
   - **Largura:** o espaço destinado à coluna. Confira a soma das larguras em relação à página.
   - **Alinhamento:** escolha como o conteúdo fica posicionado na célula.
   - **Formato:** quando aplicável, escolha como datas, números, moedas ou percentuais serão exibidos.
   - **Rodapé:** opcionalmente, configure um cálculo para aparecer depois dos registros, como a soma de uma coluna numérica.
4. Use **+ Coluna** para acrescentar uma coluna e o botão de remoção para excluir uma.
5. Escolha a cor do cabeçalho e, se desejar, uma cor para linhas alternadas em **Zebra**.
6. Deixe **Repetir cabeçalho** ligado se a tabela puder continuar em outra página.
7. Confira na pré-visualização se os títulos, valores e totais estão legíveis.

![Ilustração de uma tabela com cabeçalho, registros e rodapé de total](images/tabela-exemplo.svg)

*Ilustração educativa de uma tabela. Os dados são fictícios.*

### Dicas

- Use uma tabela quando precisar ver cada registro. Para resumir ou cruzar grupos, prefira uma matriz.
- Dê nomes curtos e claros aos cabeçalhos.
- Aumente a largura de campos longos ou reduza o texto do cabeçalho.
- Use formatos consistentes para valores da mesma natureza.
- Se o rodapé ficar vazio ou mostrar erro, confira se a expressão do rodapé é compatível com os dados da coluna.
- Em PDF, a tabela pode continuar em páginas seguintes. Confira se o cabeçalho se repete e se nenhuma coluna ultrapassa a área útil.

## Matriz

Use uma matriz quando precisar cruzar grupos de linhas e colunas, de forma semelhante a uma tabela dinâmica.

Por exemplo, uma matriz pode apresentar vendas por **região** nas linhas e por **trimestre** nas colunas, com quantidade e valor como medidas.

![Exemplo de relatório paginado com resumo](../screenshots/09-preview-totais.png)

O exemplo `vendas_matriz` demonstra regiões e produtos nas linhas, trimestres nas colunas e duas medidas: quantidade e valor. Ele também mostra subtotais e total geral.

### Quando usar

Escolha uma **Matriz** para comparar valores em cruzamentos de categorias, como:

- vendas por região e período;
- quantidade produzida por máquina e turno;
- resultados de inspeção por produto e tipo de teste;
- despesas por departamento e mês.

Se a pessoa que ler o relatório precisa ver cada ocorrência individual, use uma tabela em vez de uma matriz.

### Como configurar

1. Insira uma **Matriz** e selecione-a.
2. Em **Dados (query)**, escolha a consulta que fornece os campos.
3. Em **Grupos de linha**, use **+ Grupo** para definir como as linhas serão organizadas. Para cada grupo, escolha o campo em **Agrupar por** e informe um **Rótulo** legível.
4. Em **Grupos de coluna**, use **+ Grupo** para definir os cabeçalhos dinâmicos que se expandem horizontalmente.
5. Os grupos aparecem do nível **externo ao interno**. Use as setas para mudar a ordem: o grupo mais externo reúne os valores maiores e o grupo interno os detalha.
6. Escolha **Crescente** ou **Decrescente** para a ordem dos valores de cada grupo.
7. Ative **Total** nos grupos em que deseja exibir um subtotal. Você pode mudar o rótulo do total, por exemplo, para “Subtotal” ou “Total geral”.
8. Em **Valores**, use **+ Valor** para adicionar cada medida. Defina o rótulo, o campo a resumir, o tipo de cálculo, o formato, o alinhamento e a largura.
9. Ajuste, se necessário, **Canto**, **Fundo cabeçalho**, **Fundo totais**, **Larg. cab. linha** e **Repetir cabeçalho**.
10. Use **Célula vazia** para escolher o texto mostrado quando não houver registros naquele cruzamento. **Rótulo de nulo** define como identificar valores ausentes nos grupos.
11. Confira a matriz na pré-visualização, incluindo totais, cabeçalhos e largura da página.

![Ilustração de uma matriz com grupos, períodos, medidas e totais](images/matriz-exemplo.svg)

*Ilustração educativa de uma matriz; ela explica o resultado esperado, não reproduz uma captura literal da interface.*

### O que significam os cálculos

- **Soma:** soma os valores do cruzamento.
- **Média:** calcula a média dos valores.
- **Mínimo / Máximo:** mostra o menor ou o maior valor.
- **Contagem:** conta os valores não nulos.
- **Contagem distinta:** conta valores diferentes, sem repetir.

Cada célula resume os registros que pertencem simultaneamente ao grupo da linha e ao grupo da coluna. Os subtotais consideram o escopo do grupo. Um total de nível externo resume o conjunto daquele eixo.

### Dicas e limites

- Os dados devem conter campos que representem claramente os grupos e os valores a resumir.
- Escolha a agregação de acordo com o significado dos dados. Somar uma temperatura ou calcular média de identificadores normalmente não faz sentido.
- Muitos valores únicos em **Grupos de coluna** podem criar uma matriz larga e difícil de ler. Use filtros, reduza categorias ou aumente a largura/orientação da página.
- **Máx. colunas** limita a quantidade de colunas dinâmicas para proteger a legibilidade. Se o limite for excedido, o aplicativo apresenta um aviso e parte das colunas não aparece; ajuste o limite ou reduza os dados.
- A matriz pode ter cabeçalhos repetidos em novas páginas, mas isso não substitui a conferência de uma exportação extensa.
- Se um cruzamento não tiver registros, será mostrada a **Célula vazia** configurada; isso não significa necessariamente que o valor seja zero.
- Valores nulos nos campos de grupo aparecem com o texto de **Rótulo de nulo**.

## Imagens e códigos de barras

Uma imagem pode ser usada para logotipos ou ilustrações. Escolha uma origem disponível e confira o ajuste dentro da área do elemento.

### Código de barras: para que serve

O código de barras transforma um identificador em um símbolo que pode ser lido por um scanner. Use-o em etiquetas, embalagens, documentos ou outros materiais em que um leitor precise recuperar o valor.

### Como configurar

1. Insira um elemento de **Código de barras** no designer e selecione-o.
2. Em **Simbologia**, escolha o padrão apropriado para o sistema leitor. A lista depende das extensões instaladas e pode agrupar padrões lineares, 2D ou postais. Se a opção estiver marcada como experimental, teste-a antes de usar em produção.
3. Em **Dados**, escolha:
   - **Texto fixo** para um identificador que não muda entre impressões; ou
   - **Campo / expressão** para gerar um código diferente em cada registro, usando um campo disponível no relatório.
4. Confira a validação e a pré-visualização do elemento. Para valores dinâmicos, o designer pode mostrar um exemplo; a pré-visualização do relatório usa os dados reais.
5. Em **Texto legível (HRT)**, quando disponível, escolha se o valor deve aparecer acima ou abaixo das barras. Esse texto ajuda uma pessoa a ler o identificador, mas não substitui o scanner.
6. Em **Tamanho e orientação**, defina o tamanho e a rotação. Para códigos lineares, **Por módulo (X)** controla a largura da barra mais fina; **Ajustar à caixa** adapta o símbolo mantendo a proporção. **Esticar** pode deformar o símbolo e geralmente não é indicado.
7. Ajuste as cores das barras e do fundo. Prefira alto contraste e evite combinações que dificultem a leitura.
8. Se a simbologia escolhida oferecer opções adicionais, configure-as conforme os requisitos do equipamento ou processo de leitura.
9. Confira a pré-visualização e faça uma leitura de teste com o scanner que será usado no processo.

![Ilustração de um código de barras em uma etiqueta e opções de configuração](images/codigo-barras-exemplo.svg)

*A imagem é esquemática. As barras mostradas não são um código real e não podem ser lidas por scanner.*

### Cuidados importantes

- Um símbolo desenhado não garante que o scanner conseguirá lê-lo. Tamanho, contraste, impressão, papel e qualidade do leitor influenciam.
- Escolha a simbologia de acordo com o sistema que vai receber o código e o tipo/tamanho do dado.
- Não reduza o código para fazê-lo caber sem testar a leitura.
- Mantenha as cores das barras e do fundo contrastantes.
- Se o texto legível for personalizado, confira se ele representa corretamente o valor codificado.
- Um aviso de validação, uma simbologia indisponível ou um marcador de erro deve ser resolvido antes de imprimir ou distribuir.
- O layout circular é experimental e só aparece quando compatível com a simbologia selecionada.

## Comparação rápida: tabela, matriz e código de barras

| Recurso | Use quando | O resultado mostra |
|---|---|---|
| Tabela | Você precisa consultar cada registro | Uma linha por registro e colunas configuradas |
| Matriz | Você precisa resumir valores por categorias cruzadas | Linhas e colunas dinâmicas com medidas agregadas |
| Código de barras | Um identificador precisa ser lido por scanner | Um símbolo que codifica um texto ou valor do registro |

## Conexões

![Área de conexões](../screenshots/06-conexoes.png)

As conexões permitem que o aplicativo acesse bancos de dados e outras fontes configuradas. Os campos exibidos variam conforme o tipo de conexão. Use **Testar** quando disponível para confirmar o acesso.

![Formulário de conexão](../screenshots/07-conexao-form.png)

Se a conexão falhar, confira com o administrador:

- endereço e nome do banco;
- permissões do usuário;
- disponibilidade da rede e do serviço;
- configuração do driver, quando aplicável;
- método autorizado para guardar credenciais.

Não coloque senhas em campos que não sejam destinados a credenciais e não inclua segredos em relatórios compartilhados.

## Escolhendo o elemento certo

| Necessidade | Elemento recomendado |
|---|---|
| Apresentar um texto fixo | Texto |
| Exibir um valor ou cálculo | Expressão |
| Mostrar uma lista de registros | Tabela |
| Comparar categorias em linhas e colunas | Matriz |
| Exibir uma marca visual | Imagem, linha ou retângulo |
| Identificar um item por leitura óptica | Código de barras |

## Exercício: vendas por região

1. Abra o exemplo de vendas disponibilizado com o Nova Report.
2. Confira os campos de região, cliente, produto e valor.
3. Observe como os grupos organizam os registros.
4. Abra a pré-visualização e altere o período.
5. Confira linhas, subtotais e totais.
6. Compare a lista detalhada com o resumo por produto.
