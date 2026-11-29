# Gerador de PDFs do treinamento Nova Report

O script `generate_training_pdfs.py` converte os guias de `docs/treinamento/` em PDFs para distribuição.

## Saídas

- Um PDF separado para cada guia, incluindo propriedades dos objetos, bandas e página.
- `Nova-Report-Treinamento-Completo.pdf`, com capa, sumário clicável, capítulos, imagens e numeração de páginas.

Por padrão, os arquivos são gravados em `docs/treinamento/pdf/`. Essa pasta é gerada pelo utilitário e pode ser recriada a qualquer momento.

## Dependências

Python 3.10 ou superior. Para manter as dependências isoladas do restante do sistema, crie e ative um ambiente virtual na pasta `tools`:

```bash
python3 -m venv tools/.venv
source tools/.venv/bin/activate
python3 -m pip install -r tools/requirements-training-pdf.txt
```

No macOS, o WeasyPrint também precisa da biblioteca nativa Pango. Instale-a pelo Homebrew:

```bash
brew install pango
```

No Windows PowerShell, crie e ative o ambiente virtual com:

```powershell
python -m venv tools\.venv
tools\.venv\Scripts\Activate.ps1
python -m pip install -r tools\requirements-training-pdf.txt
```

Em outros sistemas, o WeasyPrint pode exigir bibliotecas nativas adicionais. Consulte a [documentação oficial de instalação do WeasyPrint](https://doc.courtbouillon.org/weasyprint/stable/first_steps.html#installation).

## Uso

Com o ambiente virtual ativo, na raiz do repositório, execute:

```bash
python3 tools/generate_training_pdfs.py
```

Opções:

```text
--only all          Gera guias individuais e guia completo (padrão)
--only individual   Gera somente os PDFs separados
--only combined     Gera somente o PDF completo
--output-dir CAMINHO Define outra pasta de saída
```

O script usa uma lista explícita e ordenada de guias para manter a ordem dos capítulos estável. As imagens Markdown são incorporadas a partir dos arquivos locais do repositório. Se um guia ou imagem referenciada não existir, o processo encerra com erro explicativo em vez de gerar PDF incompleto.
