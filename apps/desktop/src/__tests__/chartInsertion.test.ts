import { expect, it } from 'vitest';
import { blankReport } from '../domain/factory';
import { CHART_TYPES } from '../domain/types';
import { elementForPayload } from '../features/designer/dnd';
import { insertElement } from '../state/commands';
import { useReport } from '../state/reportStore';

it('insere gráficos independentes mesmo quando outro gráfico está selecionado', () => {
  useReport.getState().load(blankReport());
  for (const chartType of CHART_TYPES) insertElement('chart', { chartType });
  const elements = useReport.getState().report.bands.flatMap(b => b.elements);
  const charts = elements.filter(e => e.type === 'chart');
  expect(charts.map(c => c.chartType)).toEqual(CHART_TYPES);
  expect(new Set(charts.map(c => c.id)).size).toBe(CHART_TYPES.length);
});

it.each(CHART_TYPES)('mantém o tipo %s ao arrastar uma miniatura', chartType => {
  expect(elementForPayload(blankReport(), { elementType: 'chart', chartType }, 8, 12, 180))
    .toMatchObject({ type: 'chart', chartType, x: 8, y: 12 });
});
