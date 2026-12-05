import { useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { CHART_FAMILIES, type ChartFamily, type ChartType } from '../../domain/types';
import { useT } from '../../i18n';
import { insertElement } from '../../state/commands';
import { beginDrag, endDrag } from '../designer/dnd';

// Miniaturas estáticas (constantes do código, sem dados do usuário). Usam `currentColor`.
const F = 'fill="currentColor"';
const S = 'stroke="currentColor" stroke-width="3" fill="none"';
const LIGHT = 'fill="currentColor" opacity=".4"';
const THUMBS: Record<ChartType, string> = {
  column: `<path d="M13 46V30h12v16zm21 0V11h12v35zm21 0V21h12v25z" ${F}/>`,
  stackedColumn: `<path d="M13 46V34h12v12zm21 0V24h12v22zm21 0V30h12v16z" ${F}/><path d="M13 34V24h12v10zm21-10V8h12v16zm21 6V16h12v14z" ${LIGHT}/>`,
  percentColumn: `<path d="M13 46V28h12v18zm21 0V18h12v28zm21 0V34h12v12z" ${F}/><path d="M13 28V6h12v22zm21-10V6h12v12zm21 16V6h12v28z" ${LIGHT}/>`,
  bar: `<path d="M6 9h40v9H6zm0 13h66v9H6zm0 13h28v9H6z" ${F}/>`,
  stackedBar: `<path d="M6 9h26v9H6zm0 13h40v9H6zm0 13h18v9H6z" ${F}/><path d="M32 9h16v9H32zm14 13h24v9H46zm-22 13h16v9H24z" ${LIGHT}/>`,
  percentBar: `<path d="M6 9h40v9H6zm0 13h24v9H6zm0 13h52v9H6z" ${F}/><path d="M46 9h30v9H46zm-16 13h46v9H30zm28 13h18v9H58z" ${LIGHT}/>`,
  line: `<path d="m9 38 21-20 20 9L75 7" ${S}/>`,
  smoothLine: `<path d="M9 38C20 22 24 14 32 18s14 12 22 6S68 8 75 7" ${S}/>`,
  steppedLine: `<path d="M9 38h16V22h18v8h16V9h16" ${S}/>`,
  lineMarkers: `<path d="m9 38 21-20 20 9L75 7" ${S}/><circle cx="9" cy="38" r="4" ${F}/><circle cx="30" cy="18" r="4" ${F}/><circle cx="50" cy="27" r="4" ${F}/><circle cx="75" cy="7" r="4" ${F}/>`,
  area: `<path d="M9 38 30 18 50 27 75 7V46H9Z" ${LIGHT}/><path d="m9 38 21-20 20 9L75 7" ${S}/>`,
  smoothArea: `<path d="M9 38C20 22 24 14 32 18s14 12 22 6S68 8 75 7V46H9Z" ${LIGHT}/><path d="M9 38C20 22 24 14 32 18s14 12 22 6S68 8 75 7" ${S}/>`,
  stackedArea: `<path d="M9 40 30 32 50 36 75 26V46H9Z" ${F}/><path d="M9 40 30 32 50 36 75 26 75 8 50 20 30 14 9 28Z" ${LIGHT}/>`,
  percentArea: `<path d="M9 30 30 22 50 32 75 18V46H9Z" ${F}/><path d="M9 30 30 22 50 32 75 18V5H9Z" ${LIGHT}/>`,
  pie: `<circle cx="42" cy="26" r="20" ${LIGHT}/><path d="M42 26V6a20 20 0 0 1 17 30Z" ${F}/>`,
  explodedPie: `<path d="M39 28V9a19 19 0 1 0 16.45 28.5Z" ${LIGHT}/><path d="M45 24.5V5.5a19 19 0 0 1 16.45 28.5Z" ${F}/>`,
  doughnut: `<circle cx="42" cy="26" r="16" stroke="currentColor" stroke-width="8" fill="none" opacity=".4"/><path d="M42 10a16 16 0 0 1 14 24" stroke="currentColor" stroke-width="8" fill="none"/>`,
  explodedDoughnut: `<path d="M38 13a16 16 0 1 0 13.86 24" stroke="currentColor" stroke-width="8" fill="none" opacity=".4"/><path d="M45 8.5a16 16 0 0 1 13.86 24" stroke="currentColor" stroke-width="8" fill="none"/>`,
  funnel: `<path d="M12 4h60l-9 13H21zm11 16h38l-8 12H31zm10 15h18l-4 13h-10z" ${F}/>`,
  pyramid: `<path d="M42 3 50 16H34z" ${LIGHT}/><path d="M33 19h18l8 12H25z" ${F}/><path d="M23 34h38l9 14H14z" ${LIGHT}/>`,
  range: `<path d="M9 30 30 14 50 20 75 6V22L50 34 30 30 9 42Z" ${LIGHT}/><path d="M9 30 30 14 50 20 75 6M9 42l21-12 20 4 25-12" stroke="currentColor" stroke-width="2" fill="none"/>`,
  smoothRange: `<path d="M9 30C20 16 26 12 34 16s14 6 22 2 14-10 19-12V22C69 24 60 34 55 34S40 28 30 30 14 38 9 42Z" ${LIGHT}/><path d="M9 30C20 16 26 12 34 16s14 6 22 2 14-10 19-12M9 42C14 38 20 32 30 30s20 4 25 4 14-10 20-12" stroke="currentColor" stroke-width="2" fill="none"/>`,
  rangeColumn: `<path d="M13 34V18h12v16zm21-8V7h12v19zm21 10V15h12v21z" ${F}/><path d="M19 44v-8m21 8V28m21 16v-6" stroke="currentColor" stroke-width="1.5" stroke-dasharray="2 2" opacity=".6"/>`,
  rangeBar: `<path d="M24 9h26v9H24zm12 13h34v9H36zm-16 13h28v9H20z" ${F}/><path d="M8 13.5h14m-14 13h26m-26 13h10" stroke="currentColor" stroke-width="1.5" stroke-dasharray="2 2" opacity=".6"/>`,
  stock: `<path d="M18 8v30M12 16h6m0 14h6M42 14v30M36 36h6m0-16h6M66 6v26M60 26h6m0-14h6" ${S}/>`,
  candlestick: `<path d="M18 8v32M42 12v32M66 4v28" stroke="currentColor" stroke-width="2"/><path d="M13 16h10v14H13zm48-8h10v14H61z" ${F}/><path d="M37 20h10v16H37z" stroke="currentColor" stroke-width="2" fill="none"/>`,
  errorBar: `<path d="M18 12v24M13 12h10M13 36h10M42 6v20M37 6h10M37 26h10M66 18v24M61 18h10M61 42h10" stroke="currentColor" stroke-width="2"/><circle cx="18" cy="24" r="4" ${F}/><circle cx="42" cy="16" r="4" ${F}/><circle cx="66" cy="30" r="4" ${F}/>`,
  boxPlot: `<path d="M24 4v10m0 16v14M18 4h12M18 44h12M58 10v8m0 14v10M52 10h12M52 42h12" stroke="currentColor" stroke-width="2"/><path d="M16 14h16v16H16zm34 4h16v14H50z" ${LIGHT}/><path d="M16 22h16M50 26h16" stroke="currentColor" stroke-width="3"/>`,
  scatter: `<g ${F}><circle cx="14" cy="38" r="3"/><circle cx="24" cy="30" r="3"/><circle cx="32" cy="34" r="3"/><circle cx="42" cy="22" r="3"/><circle cx="52" cy="26" r="3"/><circle cx="62" cy="14" r="3"/><circle cx="72" cy="10" r="3"/></g>`,
  bubble: `<g ${F} opacity=".7"><circle cx="18" cy="34" r="6"/><circle cx="38" cy="22" r="11"/><circle cx="62" cy="14" r="8"/><circle cx="66" cy="38" r="4"/></g>`,
  polar: `<g stroke="currentColor" fill="none" opacity=".4"><circle cx="42" cy="26" r="21"/><circle cx="42" cy="26" r="11"/><path d="M42 5v42M21 26h42"/></g><path d="M42 13l13 6 7 13-15 9-14-7" stroke="currentColor" stroke-width="2" fill="none"/><g ${F}><circle cx="42" cy="13" r="2.5"/><circle cx="55" cy="19" r="2.5"/><circle cx="62" cy="32" r="2.5"/><circle cx="47" cy="41" r="2.5"/><circle cx="33" cy="34" r="2.5"/></g>`,
  radar: `<g stroke="currentColor" fill="none" opacity=".4"><path d="M42 4 63 19 55 45H29L21 19Z"/><path d="M42 15.5 52.5 23 48.5 36H35.5L31.5 23Z"/><path d="M42 27V4m0 23 21-8m-21 8 13 18m-13-18-13 18m13-18-21-8"/></g><path d="M42 10 58 21 50 40H32L28 22Z" ${LIGHT}/><path d="M42 10 58 21 50 40H32L28 22Z" stroke="currentColor" stroke-width="2" fill="none"/>`,
};
const NO_AXES = new Set<ChartType>([...CHART_FAMILIES.shape, ...CHART_FAMILIES.polar]);

export function ChartThumbnail({ type }: { type: ChartType }) {
  return <svg viewBox="0 0 84 52" width="56" height="35" aria-hidden="true">
    {!NO_AXES.has(type) && <path d="M6 4v42h73" stroke="currentColor" opacity=".45" fill="none" />}
    <g dangerouslySetInnerHTML={{ __html: THUMBS[type] }} />
  </svg>;
}

/** Largura preferida do popover; encolhe para caber na janela (ver `.chart-gallery`). */
export const GALLERY_WIDTH = 416;
const GALLERY_MARGIN = 8;

/** Posição do popover dentro da janela, a partir do botão que o abre. */
export function galleryPosition(trigger: Pick<DOMRect, 'left' | 'bottom'>, viewport: { width: number; height: number }) {
  const width = Math.min(GALLERY_WIDTH, viewport.width - 2 * GALLERY_MARGIN);
  const top = trigger.bottom + 4;
  return {
    top,
    left: Math.max(GALLERY_MARGIN, Math.min(trigger.left, viewport.width - width - GALLERY_MARGIN)),
    width,
    maxHeight: Math.max(160, Math.min(viewport.height * 0.8, viewport.height - top - GALLERY_MARGIN)),
  };
}

/** Início do arraste de um bloco da galeria: o canvas cria o gráfico com este `chartType` no drop. */
export const chartDragStart = (type: ChartType, label: string) => (e: React.DragEvent) =>
  beginDrag(e, { elementType: 'chart', chartType: type, label });

/**
 * Bloco da galeria. A classe `chart-choice` libera a quebra de linha (a regra global
 * `button { white-space: nowrap }` vale para o resto da ribbon) e fixa o tamanho do bloco;
 * o rótulo vai até duas linhas e o nome completo fica em `title` e `aria-label`.
 */
export function ChartChoice({ type, label, onPick, onDragStart, onDragEnd }: {
  type: ChartType; label: string; onPick?: () => void;
  onDragStart?: (e: React.DragEvent) => void; onDragEnd?: () => void;
}) {
  return <button type="button" className="chart-choice" draggable title={label} aria-label={label}
    data-chart-type={type} onDragStart={onDragStart} onDragEnd={onDragEnd} onClick={onPick}>
    <ChartThumbnail type={type} /><span className="chart-choice-label">{label}</span>
  </button>;
}

export function InsertChartMenu({ disabled }: { disabled: boolean }) {
  const tr = useT();
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    if (!open) return;
    if (disabled) { setOpen(false); return; }
    panel.current?.querySelector('button')?.focus();
    const outside = (e: MouseEvent | FocusEvent) => {
      if (!panel.current?.contains(e.target as Node) && !trigger.current?.contains(e.target as Node)) setOpen(false);
    };
    const escape = (e: KeyboardEvent) => {
      if (e.key === 'Escape') { setOpen(false); trigger.current?.focus(); }
    };
    document.addEventListener('mousedown', outside);
    document.addEventListener('focusin', outside);
    // A posição vem do rect lido no render; ao redimensionar, fecha em vez de ficar fora do lugar.
    const resize = () => setOpen(false);
    document.addEventListener('keydown', escape);
    window.addEventListener('resize', resize);
    return () => {
      document.removeEventListener('mousedown', outside);
      document.removeEventListener('focusin', outside);
      document.removeEventListener('keydown', escape);
      window.removeEventListener('resize', resize);
    };
  }, [open, disabled]);

  const rect = trigger.current?.getBoundingClientRect();
  return <>
    <button ref={trigger} type="button" className="rb-btn large" disabled={disabled}
      title={disabled ? tr('why.design') : tr('chart.insert')} aria-haspopup="dialog" aria-expanded={open && !disabled}
      onClick={() => setOpen(!open)}>
      <span className="rb-icon" aria-hidden>▥</span><span className="rb-label">{tr('chart.gallery')} ▾</span>
    </button>
    {open && !disabled && rect && createPortal(
      <div ref={panel} role="dialog" aria-label={tr('chart.insert')} className="chart-gallery"
        style={galleryPosition(rect, { width: window.innerWidth, height: window.innerHeight })}>
        <strong>{tr('chart.insert')}</strong>
        {(Object.keys(CHART_FAMILIES) as ChartFamily[]).map(family => <section key={family} aria-labelledby={`chart-family-${family}`}>
          <h5 id={`chart-family-${family}`}>{tr(`chart.family.${family}`)}</h5>
          <div className="chart-choices">
            {CHART_FAMILIES[family].map(type => {
              const label = tr(`chart.${type}`);
              return <ChartChoice key={type} type={type} label={label}
                onDragStart={chartDragStart(type, label)}
                onDragEnd={() => { endDrag(); setOpen(false); }}
                onPick={() => { insertElement('chart', { chartType: type }); setOpen(false); trigger.current?.focus(); }} />;
            })}
          </div>
        </section>)}
      </div>, document.body)}
  </>;
}
