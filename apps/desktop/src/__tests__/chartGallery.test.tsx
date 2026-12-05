// @ts-expect-error -- o projeto não instala @types/node; o Vitest roda em Node (o Vite esvazia CSS importado, até com ?raw).
import { readFileSync } from 'node:fs';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { CHART_TYPES } from '../domain/types';
import { ChartChoice, ChartThumbnail, GALLERY_WIDTH, galleryPosition } from '../features/ribbon/InsertChartMenu';

const css: string = readFileSync(new URL('../styles.css', import.meta.url), 'utf8');
/** Corpo da regra CSS com exatamente este seletor. */
const rule = (selector: string) => {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  return css.match(new RegExp(`(?:^|\\n)${escaped}\\s*\\{([^}]*)\\}`))?.[1] ?? '';
};

describe('galeria "Inserir novo gráfico"', () => {
  it('marca o bloco e o rótulo com as classes que liberam a quebra e expõe o nome completo', () => {
    const label = 'Colunas 100% empilhadas';
    const html = renderToStaticMarkup(<ChartChoice type="percentColumn" label={label} />);
    expect(html).toContain('class="chart-choice"');
    expect(html).toContain('class="chart-choice-label"');
    expect(html).toContain(`title="${label}"`);
    expect(html).toContain(`aria-label="${label}"`);
    expect(html).toMatch(/^<button type="button"/);
  });

  it('o CSS sobrepõe o nowrap global só nos botões da galeria', () => {
    expect(rule('button')).toMatch(/white-space:\s*nowrap/);
    expect(rule('.chart-choices .chart-choice')).toMatch(/white-space:\s*normal/);
    expect(rule('.chart-choices .chart-choice')).toMatch(/min-width:\s*0/);
    const label = rule('.chart-choice-label');
    expect(label).toMatch(/white-space:\s*normal/);
    expect(label).toMatch(/-webkit-line-clamp:\s*2/);
    expect(rule('.chart-choices')).toMatch(/minmax\(0,\s*1fr\)/);
    expect(rule('.chart-choices')).toMatch(/grid-auto-rows:\s*\d+px/);
  });

  it('cada um dos tipos tem miniatura própria', () => {
    const thumbs = CHART_TYPES.map(type => renderToStaticMarkup(<ChartThumbnail type={type} />));
    expect(thumbs.every(t => t.includes('<path') || t.includes('<circle'))).toBe(true);
    expect(new Set(thumbs).size).toBe(CHART_TYPES.length);
  });

  it('posiciona o popover dentro da janela', () => {
    expect(galleryPosition({ left: 300, bottom: 100 }, { width: 1280, height: 800 }))
      .toMatchObject({ left: 300, top: 104, width: GALLERY_WIDTH });
    const narrow = galleryPosition({ left: 500, bottom: 100 }, { width: 642, height: 790 });
    expect(narrow.left + narrow.width).toBeLessThanOrEqual(642 - 8);
    const tiny = galleryPosition({ left: 200, bottom: 100 }, { width: 360, height: 640 });
    expect(tiny).toMatchObject({ left: 8, width: 344 });
    expect(tiny.top + tiny.maxHeight).toBeLessThanOrEqual(640 - 8);
  });
});
