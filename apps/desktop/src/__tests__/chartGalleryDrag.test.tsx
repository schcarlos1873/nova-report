// Arraste de um bloco da galeria até o canvas, sem DOM: o projeto não tem jsdom e o Konva
// precisaria do pacote nativo `canvas` em Node. O teste dispara o `onDragStart` do botão real
// (`ChartChoice` com o handler que a galeria usa) sobre um DataTransfer falso e depois faz o
// que o `onDrop` do DesignerCanvas faz com o payload: `draggedPayload(e)` + `elementForPayload`.
// Fica de fora o cálculo do ponto (Konva `getPointerPosition` → banda/mm) do DesignerCanvas.
import type { DragEvent, ReactElement } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { blankReport } from '../domain/factory';
import type { ChartType } from '../domain/types';
import { DND_MIME, draggedPayload, elementForPayload, endDrag } from '../features/designer/dnd';
import { ChartChoice, chartDragStart } from '../features/ribbon/InsertChartMenu';

function fakeDataTransfer() {
  const data = new Map<string, string>();
  return {
    data,
    effectAllowed: 'none',
    dropEffect: 'none',
    setData: (k: string, v: string) => void data.set(k, v),
    getData: (k: string) => data.get(k) ?? '',
  };
}
const dragEvent = (dataTransfer: ReturnType<typeof fakeDataTransfer>) =>
  ({ dataTransfer, preventDefault() {} }) as unknown as DragEvent;

/** Dispara o dragstart do botão da galeria e devolve o DataTransfer preenchido. */
function dragStartFromGallery(type: ChartType, label: string) {
  const button = ChartChoice({ type, label, onDragStart: chartDragStart(type, label) }) as ReactElement<{
    draggable: boolean; 'data-chart-type': string; onDragStart: (e: DragEvent) => void;
  }>;
  expect(button.type).toBe('button');
  expect(button.props.draggable).toBe(true);
  expect(button.props['data-chart-type']).toBe(type);
  const dt = fakeDataTransfer();
  button.props.onDragStart(dragEvent(dt));
  return dt;
}

const CASES: [ChartType, string][] = [
  ['percentColumn', 'Colunas 100% empilhadas'],
  ['explodedPie', 'Pizza destacada'],
  ['candlestick', 'Candlestick'],
  ['radar', 'Radar'],
];

describe('arrastar da galeria para o canvas', () => {
  afterEach(() => endDrag());

  it.each(CASES)('dragstart grava o payload de %s no DataTransfer', (type, label) => {
    const dt = dragStartFromGallery(type, label);
    expect(dt.effectAllowed).toBe('copy');
    expect(JSON.parse(dt.data.get(DND_MIME)!)).toEqual({ elementType: 'chart', chartType: type, label });
  });

  it.each(CASES)('drop insere um gráfico %s (payload lido do DataTransfer)', (type, label) => {
    const dt = dragStartFromGallery(type, label);
    endDrag(); // descarta a cópia em memória: o drop precisa achar o tipo no DataTransfer
    const payload = draggedPayload(dragEvent(dt));
    const el = elementForPayload(blankReport(), payload!, 10, 4, 180);
    expect(el).toMatchObject({ type: 'chart', chartType: type, x: 10, y: 4 });
  });

  it.each(CASES)('drop insere um gráfico %s (payload em memória, WebView sem MIME customizado)', (type, label) => {
    dragStartFromGallery(type, label);
    const empty = fakeDataTransfer();
    const payload = draggedPayload(dragEvent(empty));
    expect(elementForPayload(blankReport(), payload!, 0, 0, 180)).toMatchObject({ type: 'chart', chartType: type });
  });

  it('dragend limpa o payload: um drop depois disso não insere nada', () => {
    dragStartFromGallery('line', 'Linha');
    endDrag();
    expect(draggedPayload(dragEvent(fakeDataTransfer()))).toBeUndefined();
  });
});
