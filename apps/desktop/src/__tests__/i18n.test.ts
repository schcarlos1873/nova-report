import { describe, expect, it } from 'vitest';
import { ptBR } from '../i18n/pt-BR';
import { enUS } from '../i18n/en-US';
import { esES } from '../i18n/es-ES';
import { detectLocale, translate } from '../i18n';
import { groupFonts } from '../components/FontSelect';

const params = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(',');

describe('dicionários', () => {
  it('têm as mesmas chaves, sem textos vazios e com os mesmos parâmetros', () => {
    for (const d of [enUS, esES]) {
      expect(Object.keys(d).sort()).toEqual(Object.keys(ptBR).sort());
      for (const [k, v] of Object.entries(d)) {
        expect(v.trim(), k).not.toBe('');
        expect(params(v), k).toBe(params(ptBR[k as keyof typeof ptBR]));
      }
    }
  });
  it('interpola parâmetros e detecta o idioma', () => {
    expect(translate('en-US', 'data.errors', { n: 3 })).toBe('3 error(s)');
    expect(detectLocale(null, ['es-AR'])).toBe('es-ES');
    expect(detectLocale('en-US', ['pt-BR'])).toBe('en-US');
    expect(detectLocale(null, ['fr-FR'])).toBe('pt-BR');
  });
});

describe('seletor de fontes', () => {
  it('agrupa por origem na ordem embutida → projeto → extensão → sistema', () => {
    const g = groupFonts([
      { family: 'Arial', origin: 'sistema' },
      { family: 'OCR-B', origin: 'projeto' },
      { family: 'DejaVu Sans Mono', origin: 'embutida' },
      { family: 'Nova', origin: 'extensão nova.fonts' },
    ]);
    expect(g.map((x) => x.families[0])).toEqual(['DejaVu Sans Mono', 'OCR-B', 'Nova', 'Arial']);
  });
});
