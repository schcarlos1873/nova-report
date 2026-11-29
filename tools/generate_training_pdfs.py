#!/usr/bin/env python3
"""Gera PDFs organizados a partir dos guias Markdown do Nova Report."""

from __future__ import annotations

import argparse
import io
import re
import sys
from contextlib import redirect_stderr
from dataclasses import dataclass
from pathlib import Path
from urllib.parse import unquote, urlsplit


ROOT = Path(__file__).resolve().parents[1]
TRAINING_DIR = ROOT / "docs" / "treinamento"
DEFAULT_OUTPUT = TRAINING_DIR / "pdf"


@dataclass(frozen=True)
class Guide:
    filename: str
    pdf_filename: str
    title: str
    description: str

    @property
    def path(self) -> Path:
        return TRAINING_DIR / self.filename

    @property
    def anchor(self) -> str:
        return Path(self.filename).stem


GUIDES = (
    Guide(
        "01-primeiros-passos.md",
        "Nova-Report-Treinamento-01-Primeiros-Passos.pdf",
        "Conhecendo o Nova Report",
        "Primeiros passos, tela do aplicativo e uso do designer.",
    ),
    Guide(
        "02-dados-e-relatorios.md",
        "Nova-Report-Treinamento-02-Dados-e-Relatorios.pdf",
        "Criando relatórios e trabalhando com dados",
        "Fontes, consultas, parâmetros, grupos, tabelas e matrizes.",
    ),
    Guide(
        "04-propriedades-dos-objetos.md",
        "Nova-Report-Treinamento-03-Propriedades-dos-Objetos.pdf",
        "Propriedades dos objetos e do relatório",
        "Configuração detalhada dos elementos, bandas e página.",
    ),
    Guide(
        "03-preview-exportacao.md",
        "Nova-Report-Treinamento-04-Preview-e-Exportacao.pdf",
        "Visualizando, exportando e resolvendo problemas",
        "Pré-visualização, formatos de saída e dúvidas frequentes.",
    ),
)

CSS = """
@page {
  size: A4;
  margin: 22mm 19mm 22mm;
  @top-left {
    content: "NOVA REPORT  /  GUIA DO USUÁRIO";
    color: #64748b;
    font: 8pt sans-serif;
    letter-spacing: 1.1pt;
  }
  @bottom-left {
    content: "Treinamento do aplicativo Nova Report";
    color: #64748b;
    font: 8pt sans-serif;
  }
  @bottom-right {
    content: "Página " counter(page) " de " counter(pages);
    color: #64748b;
    font: 8pt sans-serif;
  }
}
@page:first {
  @top-left { content: none; }
  @bottom-left { content: none; }
  @bottom-right { content: none; }
}
* { box-sizing: border-box; }
body {
  color: #172033;
  font-family: "DejaVu Sans", "Arial", sans-serif;
  font-size: 10pt;
  line-height: 1.55;
}
h1, h2, h3, h4 { color: #12345a; line-height: 1.2; }
h1 { font-size: 25pt; margin: 0 0 16pt; }
h2 {
  font-size: 17pt;
  margin: 24pt 0 9pt;
  padding-bottom: 5pt;
  border-bottom: 1px solid #dbe4ef;
}
h3 { font-size: 12pt; margin: 17pt 0 6pt; }
p { margin: 5pt 0 10pt; }
a { color: #1459a6; text-decoration: none; }
ul, ol { padding-left: 22pt; }
li { margin: 3pt 0; }
table {
  border-collapse: collapse;
  width: 100%;
  margin: 10pt 0 14pt;
  font-size: 9pt;
}
th {
  background: #e8eff7;
  color: #12345a;
  text-align: left;
  font-weight: bold;
}
th, td { border: 1px solid #cbd5e1; padding: 6pt 7pt; vertical-align: top; }
tr { break-inside: avoid; }
img {
  display: block;
  max-width: 100%;
  max-height: 175mm;
  object-fit: contain;
  margin: 12pt auto;
}
figure { break-inside: avoid; margin: 12pt 0; }
blockquote {
  margin: 10pt 0;
  padding: 7pt 12pt;
  background: #f1f6fb;
  border-left: 3pt solid #3478b8;
}
code {
  font-family: "DejaVu Sans Mono", monospace;
  font-size: 8.5pt;
  background: #f1f5f9;
  padding: 1pt 3pt;
}
pre {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  background: #f1f5f9;
  padding: 9pt;
  border: 1px solid #dbe4ef;
  border-radius: 4pt;
  break-inside: avoid;
}
pre code { padding: 0; background: transparent; }
hr { border: 0; border-top: 1px solid #cbd5e1; margin: 18pt 0; }
.cover {
  min-height: 245mm;
  display: flex;
  flex-direction: column;
  justify-content: center;
  page-break-after: always;
}
.cover-mark {
  color: #2870ad;
  font-size: 11pt;
  font-weight: bold;
  letter-spacing: 2pt;
  margin-bottom: 22pt;
}
.cover h1 { font-size: 36pt; max-width: 145mm; }
.cover p { color: #52647a; font-size: 13pt; max-width: 135mm; }
.cover-rule { width: 38mm; border-top: 4pt solid #3a83bd; margin: 22pt 0; }
.contents { page-break-after: always; }
.contents li { margin: 11pt 0; }
.guide-start { page-break-before: always; }
.guide-start h1 { color: #0f3c68; }
.small-note { color: #64748b; font-size: 9pt; }
"""


def markdown_to_html(text: str) -> str:
    try:
        import markdown
    except ImportError as exc:
        raise RuntimeError(
            "Dependências ausentes. Instale com: "
            "python -m pip install -r tools/requirements-training-pdf.txt"
        ) from exc
    return markdown.markdown(
        text,
        extensions=["extra", "toc", "sane_lists"],
        output_format="html5",
    )


def resolve_markdown_assets(text: str, guide: Guide, combined: bool) -> str:
    """Converte imagens locais em file URI, sem alterar os arquivos-fonte."""
    pattern = re.compile(r"(!\[[^\]]*\]\()([^)]+)(\))")

    def replace(match: re.Match[str]) -> str:
        prefix, raw_target, suffix = match.groups()
        target = raw_target.strip()
        if target.startswith(("http://", "https://", "data:")):
            return match.group(0)
        parsed = urlsplit(target)
        asset_path = (guide.path.parent / unquote(parsed.path)).resolve()
        if not asset_path.is_file():
            raise FileNotFoundError(
                f"Imagem não encontrada em {guide.filename}: {parsed.path}"
            )
        return f"{prefix}{asset_path.as_uri()}{suffix}"

    return pattern.sub(replace, text)


def guide_html(guide: Guide, combined: bool) -> str:
    source = guide.path.read_text(encoding="utf-8")
    source = resolve_markdown_assets(source, guide, combined)
    html = markdown_to_html(source)
    if combined:
        html = f'<section id="{guide.anchor}" class="guide-start">{html}</section>'
    return html


def document_html(title: str, body: str, include_cover: bool = False) -> str:
    cover = ""
    if include_cover:
        cover = f"""
        <section class="cover">
          <div class="cover-mark">NOVA REPORT</div>
          <h1>{title}</h1>
          <div class="cover-rule"></div>
          <p>Material de treinamento para usuários do aplicativo.</p>
          <p class="small-note">Guia de uso · edição gerada a partir da documentação Markdown</p>
        </section>
        """
    return f"""<!doctype html>
    <html lang="pt-BR">
      <head>
        <meta charset="utf-8">
        <title>{title}</title>
        <style>{CSS}</style>
      </head>
      <body>{cover}{body}</body>
    </html>"""


def render_pdf(html: str, output: Path) -> None:
    try:
        # WeasyPrint escreve seu próprio diagnóstico na importação; capturamos para
        # apresentar uma única mensagem de erro mais útil ao usuário.
        with redirect_stderr(io.StringIO()):
            from weasyprint import HTML
    except ImportError as exc:
        raise RuntimeError(
            "Dependência ausente. Instale com: "
            "python -m pip install -r tools/requirements-training-pdf.txt"
        ) from exc
    except OSError as exc:
        raise RuntimeError(
            "O WeasyPrint foi instalado, mas não conseguiu carregar uma biblioteca nativa "
            f"necessária ({exc}). No macOS, instale o Pango com `brew install pango` e "
            "execute novamente dentro do mesmo ambiente virtual. "
            "Consulte https://doc.courtbouillon.org/weasyprint/stable/first_steps.html#installation "
            "para outros sistemas."
        ) from exc
    output.parent.mkdir(parents=True, exist_ok=True)
    HTML(string=html, base_url=ROOT.as_uri()).write_pdf(str(output))


def build_toc() -> str:
    items = "".join(
        f'<li><a href="#{guide.anchor}"><strong>{guide.title}</strong></a>'
        f'<br><span class="small-note">{guide.description}</span></li>'
        for guide in GUIDES
    )
    return f'<section class="contents"><h1>Conteúdo</h1><ol>{items}</ol></section>'


def generate(output_dir: Path, individual: bool = True, combined: bool = True) -> list[Path]:
    if not TRAINING_DIR.is_dir():
        raise FileNotFoundError(f"Pasta de treinamento não encontrada: {TRAINING_DIR}")
    for guide in GUIDES:
        if not guide.path.is_file():
            raise FileNotFoundError(f"Guia não encontrado: {guide.path}")

    created: list[Path] = []
    if individual:
        for guide in GUIDES:
            html = document_html(
                f"Nova Report — {guide.title}",
                guide_html(guide, combined=False),
                include_cover=True,
            )
            destination = output_dir / guide.pdf_filename
            render_pdf(html, destination)
            created.append(destination)

    if combined:
        sections = "".join(guide_html(guide, combined=True) for guide in GUIDES)
        body = build_toc() + sections
        html = document_html("Nova Report — Treinamento completo", body, include_cover=True)
        destination = output_dir / "Nova-Report-Treinamento-Completo.pdf"
        render_pdf(html, destination)
        created.append(destination)
    return created


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Converte os guias Markdown do usuário do Nova Report em PDFs organizados."
    )
    parser.add_argument(
        "--output-dir",
        type=Path,
        default=DEFAULT_OUTPUT,
        help=f"pasta de saída (padrão: {DEFAULT_OUTPUT.relative_to(ROOT)})",
    )
    parser.add_argument(
        "--only",
        choices=("all", "individual", "combined"),
        default="all",
        help="gera todos os PDFs, somente os individuais ou somente o guia completo",
    )
    args = parser.parse_args()

    output_dir = args.output_dir.expanduser().resolve()
    try:
        created = generate(
            output_dir,
            individual=args.only in ("all", "individual"),
            combined=args.only in ("all", "combined"),
        )
    except (FileNotFoundError, RuntimeError) as exc:
        print(f"Erro: {exc}", file=sys.stderr)
        return 1

    for path in created:
        print(f"PDF criado: {path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
