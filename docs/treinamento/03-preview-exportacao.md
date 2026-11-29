# 4. Visualizando, exportando e resolvendo problemas

## Pré-visualização

![Pré-visualização do relatório](../screenshots/08-preview.png)

A pré-visualização permite conferir o relatório antes de compartilhá-lo ou imprimir.

Na tela de pré-visualização, você pode:

- navegar entre páginas;
- ajustar o zoom;
- preencher parâmetros e aplicar filtros;
- atualizar os dados quando necessário;
- conferir avisos;
- exportar para os formatos disponíveis.

O tempo de atualização pode variar conforme a fonte de dados, a quantidade de registros e o tamanho do relatório.

![Pré-visualização com totais e resumo](../screenshots/09-preview-totais.png)

## Atualizar os dados

Quando os dados exibidos parecerem desatualizados, use a opção de atualizar dados, se disponível. Alterar somente o layout pode atualizar a visualização sem consultar novamente a fonte. Para garantir dados recentes, faça a atualização explícita.

## Exportar

O Nova Report oferece opções como PDF, Excel, CSV e Typst conforme os recursos disponíveis na versão instalada.

| Formato | Uso comum |
|---|---|
| PDF | Compartilhar ou imprimir o relatório paginado |
| Excel | Analisar os dados em uma planilha |
| CSV | Trocar dados tabulares com outros sistemas |
| Typst | Uso técnico do conteúdo de renderização, quando disponibilizado |

PDF é normalmente a melhor opção para preservar a apresentação paginada. Excel e CSV são voltados principalmente aos dados e podem não reproduzir cores, imagens, agrupamentos ou paginação como aparecem no PDF.

Antes de enviar um arquivo:

1. confira os parâmetros aplicados;
2. percorra todas as páginas;
3. veja se tabelas e matrizes estão legíveis;
4. confira totais, datas, números e imagens;
5. abra o arquivo exportado para confirmar o resultado.

## Avisos e erros

O aplicativo pode exibir avisos sem impedir a criação de todas as páginas. Leia a mensagem e identifique o elemento ou dado relacionado. Corrija erros importantes e gere a pré-visualização novamente.

## Problemas comuns

| O que acontece | O que conferir |
|---|---|
| O relatório não abre | Peça uma cópia válida do arquivo e confirme se ele foi criado em uma versão compatível |
| Não aparecem campos | Atualize os campos da consulta e confira se ela foi executada com sucesso |
| A consulta retorna erro | Verifique a conexão, os filtros e as permissões com o administrador |
| A lista de um filtro está vazia | Preencha primeiro os filtros dos quais essa lista depende |
| A expressão apresenta erro | Confira nomes dos campos e tipos de dados |
| Totais ou grupos parecem incorretos | Confira a ordenação e a configuração dos grupos |
| A matriz ficou muito larga | Reduza categorias/filtros ou peça ajuste do layout |
| Uma imagem não aparece | Verifique se a imagem continua disponível e se a origem está correta |
| O código de barras mostra um aviso | Confira simbologia, valor e disponibilidade da configuração |
| O PDF está diferente do Excel/CSV | Esses formatos têm finalidades diferentes; Excel/CSV não necessariamente preservam o layout |
| A pré-visualização parece antiga | Atualize os dados e aplique novamente os parâmetros |
| O arquivo exportado está incompleto | Revise avisos e confira todas as páginas/abas do arquivo |

## Boas práticas de compartilhamento

- Exporte somente os dados que o destinatário está autorizado a acessar.
- Confira filtros e parâmetros antes de gerar o arquivo.
- Evite compartilhar arquivos com informações pessoais ou confidenciais sem autorização.
- Use nomes de arquivo que indiquem o conteúdo e o período.
- Se o resultado continuar incorreto, envie ao suporte uma descrição do que esperava, do que ocorreu e uma captura de tela sem dados confidenciais.
