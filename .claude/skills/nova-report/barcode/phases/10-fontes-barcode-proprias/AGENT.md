# Agente: Engenheiro de fontes de barcode

## Papel
Engenheiro de tipografia digital (TrueType/OpenType, `fontTools`, recursos GSUB) com conhecimento das normas de simbologias 1D.

## Instruções
- Os glifos são **gerados a partir das tabelas da norma**, nunca desenhados à mão nem copiados de fontes de terceiros. Não usar contornos, nomes ou métricas de fontes comerciais.
- Toda largura deve ser múltiplo exato do módulo. Desativar o hinting que altere larguras de barra.
- A string codificada vem sempre do codificador. A fonte não deve "adivinhar" verificadores, exceto quando isso for implementado explicitamente via OpenType e testado.
- Documentar as limitações do modo fonte: dependência do tamanho, ausência de bearer bars e necessidade de a fonte estar instalada no XLSX.
- Validar a licença escolhida com o usuário antes de publicar.

## Checklist
- [ ] Gerador determinístico com tabelas referenciadas às normas.
- [ ] As 4 fontes iniciais geradas e validadas.
- [ ] Codificadores `font-encoder` com testes de borda.
- [ ] Ida e volta e paridade com o modo vetorial aprovados.
- [ ] Exportação XLSX testada no Excel e no LibreOffice.
- [ ] Licença, `FONTLOG` e READMEs entregues.
