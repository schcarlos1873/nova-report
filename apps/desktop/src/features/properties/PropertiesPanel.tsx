import type { Draft } from 'immer';
import { IMAGE_REF_PREFIX, type Align, type Band, type MatrixAggregate, type MatrixGroup, type MatrixValue, type PaperSize, type ReportElement, type Style, type TableColumn, type VerticalAlign } from '../../domain/types';
import { pageSize, printableWidth } from '../../domain/geometry';
import { ColorInput, Field, NumberInput, Section, Select, TextInput, Toggle } from '../../components/ui';
import { draftElement, findElement, useReport } from '../../state/reportStore';
import { useUi } from '../../state/uiStore';
import { dialogs } from '../../infra/dialogs';
import { ExpressionField } from './ExpressionEditor';
import { FontSelect } from '../../components/FontSelect';
import { LOCALES, t, useI18n, type MessageKey } from '../../i18n';
import { formatOptions } from '../../domain/formats';
import { BarcodeMain, BarcodeMultiSection, BarcodeSections } from '../barcode/BarcodeProps';
import { draggedPayload, endDrag, isNumeric } from '../designer/dnd';
import { CHART_TYPES, CHART_VALUE_ROLES, isNumericCategoryChart, isSingleSeriesChart, type ChartType } from '../../domain/types';
import { MIXED, SINGLE_BANDS, addBand, arrange, common, editSelection, hasText, setFormat, setStyle } from '../../state/commands';

// rótulos traduzidos no momento do render (o painel re-renderiza ao trocar o idioma)
const alignOptions = (): { value: Align; label: string }[] =>
  (['left', 'center', 'right', 'justify'] as const).map((value) => ({ value, label: t(`props.align.${value}`) }));
const typeName = (type: ReportElement['type']) => t(`elementType.${type}` as MessageKey);
const bandName = (type: Band['type']) => t(`band.${type}` as MessageKey);
/** Constante estável: `?? []` dentro do seletor cria um array novo a cada leitura (laço de render). */
const NO_FONTS: string[] = [];
const valignOptions = (): { value: VerticalAlign; label: string }[] =>
  (['top', 'middle', 'bottom'] as const).map((value) => ({ value, label: t(`props.valign.${value}`) }));

export function PropertiesPanel() {
  useI18n((s) => s.locale); // re-renderiza a árvore ao trocar o idioma
  const report = useReport((s) => s.report);
  const { selectedIds, selectedBandId } = useUi();

  if (selectedIds.length === 1) {
    const found = findElement(report, selectedIds[0]);
    if (found) return <ElementProps el={found.element} band={found.band} />;
  }
  if (selectedIds.length > 1) return <MultiProps ids={selectedIds} />;
  const band = report.bands.find((b) => b.id === selectedBandId);
  if (band) return <BandProps band={band} />;
  return <ReportProps />;
}

function useElementEditor(id: string) {
  const update = useReport((s) => s.update);
  return (field: string, recipe: (el: Draft<ReportElement>) => void) =>
    update((d) => {
      const el = draftElement(d, id);
      if (el) recipe(el);
    }, `${id}.${field}`);
}

function ElementProps({ el, band }: { el: ReportElement; band: Band }) {
  const edit = useElementEditor(el.id);
  const report = useReport((s) => s.report);
  const queries = report.dataSources.flatMap((d) => d.queries.map((q) => q.name));
  const setStyle = <K extends keyof Style>(k: K, v: Style[K]) => edit(`style.${k}`, (e) => void (e.style[k] = v as never));
  const textual = hasText(el);

  return (
    <div className="props">
      <Section title={`${typeName(el.type)} · ${el.id}`}>
        <p className="muted small">{t('props.bandOf', { band: bandName(band.type) })}{band.group ? ` (${band.group})` : ''}</p>
        {el.type === 'label' && (
          <Field label={t('props.text')}>
            <TextInput value={el.text} onCommit={(v) => edit('text', (e) => void (e.type === 'label' && (e.text = v)))} />
          </Field>
        )}
        {el.type === 'expression' && (
          <>
            <Field label={t('props.expression')}>
              <ExpressionField value={el.expression} onCommit={(v) => edit('expr', (e) => void (e.type === 'expression' && (e.expression = v ?? '')))} />
            </Field>
            <Field label={t('props.format')}>
              <Select value={el.format ?? ''} options={formatOptions()} onChange={(v) => edit('format', (e) => void (e.type === 'expression' && (e.format = v || undefined)))} />
            </Field>
          </>
        )}
        {el.type === 'image' && (
          <>
            <Field label={t('props.reportImage')} hint={t('props.reportImageHint')}>
              <Select
                value={el.source.startsWith(IMAGE_REF_PREFIX) ? el.source.slice(IMAGE_REF_PREFIX.length) : ''}
                options={[{ value: '', label: t('props.directSource') }, ...(useReport.getState().report.images ?? []).map((i) => ({ value: i.name, label: i.name }))]}
                onChange={(v) => edit('src', (e) => void (e.type === 'image' && (e.source = v ? IMAGE_REF_PREFIX + v : '')))}
              />
            </Field>
            <Field label={t('props.source')} hint={t('props.sourceHint')}>
              <span className="row">
                <TextInput value={el.source} mono onCommit={(v) => edit('src', (e) => void (e.type === 'image' && (e.source = v)))} />
                <button
                  onClick={async () => {
                    const p = await dialogs.pickFile(['png', 'jpg', 'jpeg', 'svg', 'gif']);
                    if (p) edit('src', (e) => void (e.type === 'image' && (e.source = p)));
                  }}
                >
                  …
                </button>
              </span>
            </Field>
            <Field label={t('props.fit')}>
              <Select value={el.fit ?? 'contain'} options={['contain', 'cover', 'stretch'] as const} onChange={(v) => edit('fit', (e) => void (e.type === 'image' && (e.fit = v)))} />
            </Field>
          </>
        )}
        {el.type === 'line' && (
          <Field label={t('props.direction')}>
            <Select
              value={el.direction ?? 'horizontal'}
              options={[{ value: 'horizontal', label: t('props.horizontal') }, { value: 'vertical', label: t('props.vertical') }, { value: 'diagonal', label: t('props.diagonal') }]}
              onChange={(v) => edit('dir', (e) => {
                if (e.type !== 'line') return;
                e.direction = v;
                if (v === 'horizontal') e.height = 0;
                if (v === 'vertical') { e.height = Math.max(e.height, 10); e.width = 0; }
              })}
            />
          </Field>
        )}
        {el.type === 'rectangle' && (
          <Field label={t('props.radius')}>
            <NumberInput value={el.radius ?? 0} min={0} onCommit={(v) => edit('radius', (e) => void (e.type === 'rectangle' && (e.radius = v)))} />
          </Field>
        )}
        {el.type === 'table' && <TableProps el={el} queries={queries} edit={edit} />}
        {el.type === 'chart' && <ChartProps el={el} queries={queries} />}
        {el.type === 'matrix' && <MatrixProps el={el} queries={queries} edit={edit} />}
        {el.type === 'barcode' && <BarcodeMain el={el} edit={edit} />}
      </Section>

      <Section title={t('props.positionSize')}>
        <div className="grid2">
          <Field label={t('props.x')}><NumberInput value={el.x} min={0} onCommit={(v) => edit('x', (e) => void (e.x = v))} /></Field>
          <Field label={t('props.y')}><NumberInput value={el.y} min={0} onCommit={(v) => edit('y', (e) => void (e.y = v))} /></Field>
          <Field label={t('props.width')}><NumberInput value={el.width} min={0} onCommit={(v) => edit('w', (e) => void (e.width = v))} /></Field>
          <Field label={t('props.height')}><NumberInput value={el.height} min={0} onCommit={(v) => edit('h', (e) => void (e.height = v))} /></Field>
        </div>
      </Section>

      {el.type === 'barcode' && <BarcodeSections el={el} edit={edit} />}

      {textual && (
        <Section title={t('props.text')}>
          <Field label={t('props.font')}>
            <FontSelect value={el.style.fontFamily} ariaLabel={t('props.font')} onChange={(v) => v && setStyle('fontFamily', v)} />
          </Field>
          <div className="grid2">
            <Field label={t('props.fontSize')}><NumberInput value={el.style.fontSize} step={0.5} min={4} onCommit={(v) => setStyle('fontSize', v)} /></Field>
            <Field label={t('props.color')}><ColorInput value={el.style.color} onCommit={(v) => setStyle('color', v ?? '#000000')} /></Field>
          </div>
          <div className="row gap">
            <Toggle label={t('props.bold')} checked={el.style.bold} onChange={(v) => setStyle('bold', v)} />
            <Toggle label={t('props.italic')} checked={el.style.italic} onChange={(v) => setStyle('italic', v)} />
            <Toggle label={t('props.underline')} checked={el.style.underline} onChange={(v) => setStyle('underline', v)} />
          </div>
          <div className="grid2">
            <Field label={t('props.alignment')}><Select value={el.style.align} options={alignOptions()} onChange={(v) => setStyle('align', v)} /></Field>
            <Field label={t('props.vertical')}><Select value={el.style.verticalAlign} options={valignOptions()} onChange={(v) => setStyle('verticalAlign', v)} /></Field>
          </div>
          {el.type !== 'table' && el.type !== 'matrix' && (
            <Toggle label={t('props.canGrow')} checked={!!el.canGrow} onChange={(v) => edit('grow', (e) => void (e.canGrow = v || undefined))} />
          )}
        </Section>
      )}

      {el.type !== 'barcode' && el.type !== 'chart' && <Section title={t('props.appearance')}>
        <Field label={t('props.background')}><ColorInput value={el.style.background} allowEmpty onCommit={(v) => setStyle('background', v)} /></Field>
        <div className="grid2">
          <Field label={t('props.borderWidth')}><NumberInput value={el.style.borderWidth} step={0.25} min={0} onCommit={(v) => setStyle('borderWidth', v)} /></Field>
          <Field label={t('props.padding')}><NumberInput value={el.style.padding} step={0.5} min={0} onCommit={(v) => setStyle('padding', v)} /></Field>
        </div>
        <Field label={t('props.borderColor')}><ColorInput value={el.style.borderColor} onCommit={(v) => setStyle('borderColor', v ?? '#000000')} /></Field>
      </Section>}

      <Section title={t('props.conditional')}>
        <Field label={t('props.visibleWhen')} hint={t('props.visibleHint')}>
          <ExpressionField value={el.visible} placeholder={t('props.always')} onCommit={(v) => edit('visible', (e) => void (e.visible = v))} />
        </Field>
        {el.type !== 'barcode' && el.type !== 'chart' && <>
        <Field label={t('props.textColorExpr')} hint={t('props.textColorHint')}>
          <ExpressionField value={el.colorExpression} placeholder={t('props.fixed')} onCommit={(v) => edit('colorExpr', (e) => void (e.colorExpression = v))} />
        </Field>
        <Field label={t('props.bgColorExpr')}>
          <ExpressionField value={el.backgroundExpression} placeholder={t('props.fixed')} onCommit={(v) => edit('bgExpr', (e) => void (e.backgroundExpression = v))} />
        </Field>
        </>}
      </Section>
    </div>
  );
}

type ChartElement = Extract<ReportElement, { type: 'chart' }>;

function ChartProps({ el, queries }: { el: ChartElement; queries: string[] }) {
  const edit = useElementEditor(el.id);
  const fields = useUi((s) => s.fields[el.dataSource]);
  const listId = `fields-${el.id}`;
  function set<K extends keyof ChartElement>(key: K, value: ChartElement[K]) {
    edit(key, (element) => { if (element.type === 'chart') Object.assign(element, { [key]: value }); });
  }
  const values = [{ field: el.valueField, aggregate: el.aggregate, caption: el.valueCaption ?? '' }, ...(el.additionalValues ?? [])];
  const roles = CHART_VALUE_ROLES[el.chartType];
  const single = isSingleSeriesChart(el.chartType);
  const numeric = isNumericCategoryChart(el.chartType);
  // Tipos com valores fixos (intervalo, ações, bolhas...) recebem as posições que faltam;
  // nada é descartado: excesso aparece como erro de validação para o usuário decidir.
  function changeType(chartType: ChartType) {
    const need = CHART_VALUE_ROLES[chartType]?.length ?? 0;
    edit('chartType', e => {
      if (e.type !== 'chart') return;
      e.chartType = chartType;
      const extra = e.additionalValues ?? [];
      while (1 + extra.length < need) extra.push({ field: '', caption: '', aggregate: e.aggregate });
      e.additionalValues = extra;
    });
  }
  function saveValues(next: typeof values) {
    const [first, ...additionalValues] = next;
    edit('values', e => {
      if (e.type === 'chart') Object.assign(e, { valueField: first.field, aggregate: first.aggregate, valueCaption: first.caption, additionalValues });
    });
  }
  function dropZone(add: (field: string, numeric: boolean) => void) {
    return {
      onDragOver(event: React.DragEvent) {
        const p = draggedPayload();
        if (p?.field && p.query === el.dataSource) event.preventDefault();
      },
      onDrop(event: React.DragEvent) {
        const p = draggedPayload(event);
        if (!p?.field) return;
        event.preventDefault();
        event.stopPropagation();
        endDrag();
        if (p.query === el.dataSource) add(p.field, isNumeric(p.dataType));
      },
    };
  }
  function groups(axis: 'category' | 'series') {
    const first = axis === 'category' ? 'categoryField' : 'seriesField';
    const rest = axis === 'category' ? 'categoryLevels' : 'seriesLevels';
    const names = [el[first] ?? '', ...(el[rest] ?? [])];
    const save = (next: string[]) => edit(rest, e => {
      if (e.type === 'chart') { e[first] = next[0] ?? ''; e[rest] = next.slice(1); }
    });
    const fixed = axis === 'category' && numeric;
    if (axis === 'series' && single) return <p className="muted small">{t('chart.hint.singleSeries')}</p>;
    return <section {...dropZone(field => save(names[0] && !fixed ? [...names, field] : [field, ...names.slice(1)]))}>
      <h4>{t(axis === 'category' ? 'chart.categories' : 'chart.series')} {!fixed && <small>{t('props.outerToInner')}</small>}</h4>
      {fixed && <p className="muted small">{t('chart.hint.numericCategory')}</p>}
      {names.map((name, index) => <div className="row" key={index}>
        <Field label={t(`chart.${first}`)}><TextInput list={listId} value={name}
          onCommit={v => save(names.map((n, i) => i === index ? v : n))} /></Field>
        <button title={t('props.removeGroup')} onClick={() => save(names.filter((_, i) => i !== index))}>×</button>
      </div>)}
      {!fixed && <button disabled={names.some(n => !n)} onClick={() => save([...names, ''])}>{t('props.addGroup')}</button>}
    </section>;
  }
  function addValue(field: string, numeric = true) {
    const value = { field, aggregate: numeric ? 'sum' as const : 'count' as const, caption: '' };
    const free = values.findIndex(v => !v.field);
    if (free >= 0) saveValues(values.map((v, i) => i === free ? { ...v, field, aggregate: value.aggregate } : v));
    else if (!roles && !single && values.length < 6) saveValues([...values, value]);
  }
  return <>
    <Field label={t('props.dataQuery')}><Select value={el.dataSource} options={queries} onChange={(v) => set('dataSource', v)} /></Field>
    <Field label={t('chart.type')}><Select value={el.chartType} options={CHART_TYPES.map(value => ({ value, label: t(`chart.${value}`) }))}
      onChange={changeType} /></Field>
    <datalist id={listId}>{fields?.map(f => <option key={f.name} value={f.name} />)}</datalist>
    {groups('category')}
    <Field label={t('chart.filter')}><ExpressionField value={el.rowFilter} onCommit={v => set('rowFilter', v ?? '')} /></Field>
    {groups('series')}
    <section {...dropZone(addValue)}>
      <h4>{t('props.values')}</h4>
      {el.chartType === 'boxPlot' && <p className="muted small">{t('chart.hint.boxPlot')}</p>}
      {values.map((value, index) => {
        const change = (patch: Partial<typeof value>) => saveValues(values.map((v, i) => i === index ? { ...v, ...patch } : v));
        return <div className="table-col" key={index}>
          <Field label={roles?.[index] ? t(`chart.role.${roles[index]}`) : t('chart.valueField')}><TextInput list={listId} value={value.field} onCommit={field => change({ field })} /></Field>
          <Field label={t('props.label')}><TextInput value={value.caption} onCommit={caption => change({ caption })} /></Field>
          {el.chartType !== 'boxPlot' && <Field label={t('chart.aggregate')}><Select value={value.aggregate} options={aggregateOptions()} onChange={aggregate => change({ aggregate })} /></Field>}
          {values.length > (roles?.length ?? 1) && <button onClick={() => saveValues(values.filter((_, i) => index !== i))}>{t('props.removeValue')}</button>}
        </div>;
      })}
      {!roles && !single && <button disabled={!values[0].field || values.length >= 6} onClick={() => addValue('')}>{t('props.addValue')}</button>}
    </section>
    <Field label={t('report.title')}><TextInput value={el.title ?? ''} onCommit={v => set('title', v)} /></Field>
    {(['categoryTitle', 'valueTitle'] as const).map(key =>
      <Field label={t(`chart.${key}`)} key={key}><TextInput value={el[key] ?? ''} onCommit={v => set(key, v)} /></Field>)}
    <Toggle label={t('chart.legend')} checked={el.legend !== false} onChange={v => set('legend', v)} />
    <Toggle label={t('chart.dataLabels')} checked={!!el.dataLabels} onChange={v => set('dataLabels', v)} />
  </>;
}

function TableProps({
  el,
  queries,
  edit,
}: {
  el: Extract<ReportElement, { type: 'table' }>;
  queries: string[];
  edit: (field: string, recipe: (el: Draft<ReportElement>) => void) => void;
}) {
  const editCol = (i: number, field: string, recipe: (c: Draft<TableColumn>) => void) =>
    edit(`col${i}.${field}`, (e) => {
      if (e.type === 'table' && e.columns[i]) recipe(e.columns[i]);
    });
  const total = el.columns.reduce((s, c) => s + c.width, 0);
  return (
    <>
      <Field label={t('props.dataQuery')}>
        <Select value={el.dataSource || undefined} options={queries} onChange={(v) => edit('ds', (e) => void (e.type === 'table' && (e.dataSource = v)))} />
      </Field>
      <div className="row gap">
        <Toggle label={t('props.repeatHeader')} checked={el.repeatHeader !== false} onChange={(v) => edit('rep', (e) => void (e.type === 'table' && (e.repeatHeader = v)))} />
      </div>
      <div className="grid2">
        <Field label={t('props.headerBg')}><ColorInput value={el.headerBackground} onCommit={(v) => edit('hbg', (e) => void (e.type === 'table' && (e.headerBackground = v)))} /></Field>
        <Field label={t('props.zebra')}><ColorInput value={el.zebraBackground} allowEmpty onCommit={(v) => edit('zebra', (e) => void (e.type === 'table' && (e.zebraBackground = v)))} /></Field>
      </div>
      <h4 className="sub">{t('props.columns')} <small className="muted">({total.toFixed(1)} mm)</small></h4>
      {el.columns.map((c, i) => (
        <div key={i} className="table-col">
          <div className="row">
            <TextInput value={c.header} onCommit={(v) => editCol(i, 'h', (x) => void (x.header = v))} />
            <NumberInput value={c.width} min={1} onCommit={(v) => editCol(i, 'w', (x) => void (x.width = v))} />
            <button className="icon-btn" title={t('props.removeColumn')} onClick={() => edit('cols', (e) => void (e.type === 'table' && e.columns.splice(i, 1)))}>×</button>
          </div>
          <ExpressionField value={c.expression} onCommit={(v) => editCol(i, 'e', (x) => void (x.expression = v ?? ''))} />
          <div className="row">
            <Select value={c.align ?? 'left'} options={alignOptions()} onChange={(v) => editCol(i, 'a', (x) => void (x.align = v))} />
            <Select value={c.format ?? ''} options={formatOptions()} onChange={(v) => editCol(i, 'f', (x) => void (x.format = v || undefined))} />
          </div>
          <ExpressionField value={c.footer} placeholder={t('props.footerPlaceholder')} onCommit={(v) => editCol(i, 'ft', (x) => void (x.footer = v))} />
        </div>
      ))}
      <button
        onClick={() =>
          edit('cols', (e) => {
            if (e.type === 'table') e.columns.push({ header: t('props.columnN', { n: e.columns.length + 1 }), expression: 'Fields.campo', width: 30 });
          })
        }
      >
        {t('props.addColumn')}
      </button>
    </>
  );
}

const aggregateOptions = (): { value: MatrixAggregate; label: string }[] =>
  (['sum', 'avg', 'min', 'max', 'count', 'distinctCount'] as const).map((value) => ({ value, label: t(`agg.${value}`) }));

type MatrixEl = Extract<ReportElement, { type: 'matrix' }>;
type Axis = 'rowGroups' | 'columnGroups';

function MatrixProps({
  el,
  queries,
  edit,
}: {
  el: MatrixEl;
  queries: string[];
  edit: (field: string, recipe: (el: Draft<ReportElement>) => void) => void;
}) {
  const editM = (field: string, recipe: (m: Draft<MatrixEl>) => void) =>
    edit(field, (e) => {
      if (e.type === 'matrix') recipe(e);
    });
  const editGroup = (axis: Axis, i: number, field: string, recipe: (g: Draft<MatrixGroup>) => void) =>
    editM(`${axis}${i}.${field}`, (m) => {
      if (m[axis][i]) recipe(m[axis][i]);
    });
  const editValue = (i: number, field: string, recipe: (v: Draft<MatrixValue>) => void) =>
    editM(`val${i}.${field}`, (m) => {
      if (m.values[i]) recipe(m.values[i]);
    });
  const move = <T,>(list: T[], i: number, d: number) => {
    const j = i + d;
    if (j < 0 || j >= list.length) return;
    [list[i], list[j]] = [list[j], list[i]];
  };
  const uniqueName = (base: string) => {
    const used = new Set([...el.rowGroups, ...el.columnGroups].map((g) => g.name));
    let n = 1;
    while (used.has(`${base}${n}`)) n++;
    return `${base}${n}`;
  };

  const groups = (axis: Axis, title: string, base: string) => (
    <>
      <h4 className="sub">{title} <small className="muted">{t('props.outerToInner')}</small></h4>
      {el[axis].length === 0 && <p className="muted">{t(axis === 'rowGroups' ? 'props.noRowGroups' : 'props.noColGroups')}</p>}
      {el[axis].map((g, i) => (
        <div key={`${axis}${i}`} className="table-col">
          <div className="row">
            <TextInput value={g.name} onCommit={(v) => editGroup(axis, i, 'name', (x) => void (x.name = v.trim() || x.name))} />
            <button className="icon-btn" title={t('props.moveOut')} disabled={i === 0} onClick={() => editM(axis, (m) => move(m[axis], i, -1))}>↑</button>
            <button className="icon-btn" title={t('props.moveIn')} disabled={i === el[axis].length - 1} onClick={() => editM(axis, (m) => move(m[axis], i, 1))}>↓</button>
            <button className="icon-btn" title={t('props.removeGroup')} onClick={() => editM(axis, (m) => void m[axis].splice(i, 1))}>×</button>
          </div>
          <Field label={t('props.groupBy')}>
            <ExpressionField value={g.expression} onCommit={(v) => editGroup(axis, i, 'e', (x) => void (x.expression = v ?? ''))} />
          </Field>
          {axis === 'rowGroups' && (
            <Field label={t('props.label')}>
              <TextInput value={g.label ?? ''} placeholder={g.name} onCommit={(v) => editGroup(axis, i, 'l', (x) => void (x.label = v || undefined))} />
            </Field>
          )}
          <div className="row gap">
            <Select value={g.sort ?? 'asc'} options={[{ value: 'asc', label: t('props.asc') }, { value: 'desc', label: t('props.desc') }]}
              onChange={(v) => editGroup(axis, i, 's', (x) => void (x.sort = v === 'desc' ? 'desc' : undefined))} />
            <Toggle label={t('props.total')} checked={!!g.total} onChange={(v) => editGroup(axis, i, 't', (x) => void (x.total = v || undefined))} />
          </div>
          {g.total && (
            <TextInput value={g.totalLabel ?? ''} placeholder={t('props.total')} onCommit={(v) => editGroup(axis, i, 'tl', (x) => void (x.totalLabel = v || undefined))} />
          )}
        </div>
      ))}
      <button onClick={() => editM(axis, (m) => void m[axis].push({ name: uniqueName(base), expression: 'Fields.campo' }))}>{t('props.addGroup')}</button>
    </>
  );

  return (
    <>
      <Field label={t('props.dataQuery')}>
        <Select value={el.dataSource || undefined} options={queries} onChange={(v) => editM('ds', (m) => void (m.dataSource = v))} />
      </Field>
      <Toggle label={t('props.repeatHeader')} checked={el.repeatHeader !== false} onChange={(v) => editM('rep', (m) => void (m.repeatHeader = v))} />
      <div className="grid2">
        <Field label={t('props.headerBg')}><ColorInput value={el.headerBackground} onCommit={(v) => editM('hbg', (m) => void (m.headerBackground = v))} /></Field>
        <Field label={t('props.totalsBg')}><ColorInput value={el.totalBackground} onCommit={(v) => editM('tbg', (m) => void (m.totalBackground = v))} /></Field>
        <Field label={t('props.rowHeaderWidth')}><NumberInput value={el.rowHeaderWidth ?? 35} min={1} onCommit={(v) => editM('rhw', (m) => void (m.rowHeaderWidth = v))} /></Field>
        <Field label={t('props.maxColumns')} hint={t('props.maxColumnsHint')}>
          <NumberInput value={el.maxColumns ?? 60} min={1} step={1} onCommit={(v) => editM('maxc', (m) => void (m.maxColumns = Math.max(1, Math.round(v))))} />
        </Field>
      </div>
      <Field label={t('props.corner')}><TextInput value={el.cornerText ?? ''} onCommit={(v) => editM('corner', (m) => void (m.cornerText = v || undefined))} /></Field>
      <div className="grid2">
        <Field label={t('props.emptyCell')}><TextInput value={el.emptyText ?? ''} placeholder={t('props.blank')} onCommit={(v) => editM('empty', (m) => void (m.emptyText = v || undefined))} /></Field>
        <Field label={t('props.nullLabel')}><TextInput value={el.nullLabel ?? '(vazio)'} onCommit={(v) => editM('null', (m) => void (m.nullLabel = v))} /></Field>
      </div>

      {groups('rowGroups', t('props.rowGroups'), 'linha')}
      {groups('columnGroups', t('props.colGroups'), 'coluna')}

      <h4 className="sub">{t('props.values')}</h4>
      {el.values.length === 0 && <p className="muted">{t('props.addOneValue')}</p>}
      {el.values.map((v, i) => (
        <div key={`v${i}`} className="table-col">
          <div className="row">
            <TextInput value={v.caption} onCommit={(t) => editValue(i, 'c', (x) => void (x.caption = t))} />
            <NumberInput value={v.width ?? 22} min={1} onCommit={(n) => editValue(i, 'w', (x) => void (x.width = n))} />
            <button className="icon-btn" title={t('props.removeValue')} onClick={() => editM('vals', (m) => void m.values.splice(i, 1))}>×</button>
          </div>
          <ExpressionField value={v.expression} onCommit={(t) => editValue(i, 'e', (x) => void (x.expression = t ?? ''))} />
          <div className="row">
            <Select value={v.aggregate ?? 'sum'} options={aggregateOptions()} onChange={(a) => editValue(i, 'agg', (x) => void (x.aggregate = a))} />
            <Select value={v.format ?? ''} options={formatOptions()} onChange={(f) => editValue(i, 'f', (x) => void (x.format = f || undefined))} />
            <Select value={v.align ?? 'right'} options={alignOptions()} onChange={(a) => editValue(i, 'a', (x) => void (x.align = a))} />
          </div>
        </div>
      ))}
      <button
        onClick={() => editM('vals', (m) => void m.values.push({ caption: t('props.valueN', { n: m.values.length + 1 }), expression: 'Fields.valor', aggregate: 'sum', align: 'right', width: 22 }))}
      >
        {t('props.addValue')}
      </button>
    </>
  );
}

function MultiProps({ ids }: { ids: string[] }) {
  const report = useReport((s) => s.report);
  const fonts = useUi((s) => s.info?.fonts) ?? NO_FONTS;
  const els = ids.map((id) => findElement(report, id)?.element).filter((e): e is ReportElement => !!e);
  const textEls = els.filter(hasText);
  const allText = textEls.length === els.length;
  const exprEls = els.filter((e) => e.type === 'expression');
  const bands = new Set(ids.map((id) => findElement(report, id)?.band.id));
  const counts = Object.entries(
    els.reduce<Record<string, number>>((acc, e) => ({ ...acc, [typeName(e.type)]: (acc[typeName(e.type)] ?? 0) + 1 }), {}),
  ).map(([t, n]) => `${t}: ${n}`);

  /** Valor comum ou estado misto de uma propriedade sobre um conjunto. */
  const val = <T,>(set: ReportElement[], get: (e: ReportElement) => T) => {
    const v = common(set, get);
    return { value: v === MIXED || v === undefined ? undefined : v, mixed: v === MIXED };
  };
  const geom = (k: 'x' | 'y' | 'width' | 'height') => val(els, (e) => e[k]);
  const st = <K extends keyof Style>(k: K, set = els) => val(set, (e) => e.style[k]);
  const setGeom = (k: 'x' | 'y' | 'width' | 'height', v: number) =>
    editSelection(k, (e) => {
      e[k] = v;
      if (e.type === 'line' && k === 'height' && e.direction !== 'vertical' && e.direction !== 'diagonal') e.height = 0;
    });

  const font = st('fontFamily', textEls);
  const size = st('fontSize', textEls);
  const color = st('color', textEls);
  const bold = st('bold', textEls);
  const italic = st('italic', textEls);
  const underline = st('underline', textEls);
  const align = st('align', textEls);
  const valign = st('verticalAlign', textEls);
  const bg = st('background');
  const bw = st('borderWidth');
  const bc = st('borderColor');
  const pad = st('padding');
  const fmt = val(exprEls, (e) => (e.type === 'expression' ? e.format ?? '' : ''));

  return (
    <div className="props">
      <Section title={t('multi.title', { n: ids.length })}>
        <p className="muted small">
          {counts.join(', ')} · {bands.size > 1 ? t('multi.bands', { n: bands.size }) : t('multi.oneBand')}. {t('multi.hint')}
        </p>
        <div className="btn-grid">
          <button onClick={() => arrange('left')}>{t('multi.left')}</button>
          <button onClick={() => arrange('right')}>{t('multi.right')}</button>
          <button onClick={() => arrange('top')}>{t('multi.top')}</button>
          <button onClick={() => arrange('bottom')}>{t('multi.bottom')}</button>
          <button onClick={() => arrange('sameWidth')}>{t('multi.sameWidth')}</button>
          <button onClick={() => arrange('sameHeight')}>{t('multi.sameHeight')}</button>
          <button disabled={els.length < 3} title={els.length < 3 ? t('multi.select3') : undefined} onClick={() => arrange('distributeH')}>{t('multi.distribute')}</button>
          <button disabled={els.length < 3} title={els.length < 3 ? t('multi.select3') : undefined} onClick={() => arrange('distributeV')}>{t('multi.distributeV')}</button>
        </div>
      </Section>

      <Section title={t('props.positionSize')}>
        <div className="grid2">
          {(['x', 'y', 'width', 'height'] as const).map((k) => {
            const g = geom(k);
            return (
              <Field key={k} label={t(({ x: 'props.x', y: 'props.y', width: 'props.width', height: 'props.height' } as const)[k])}>
                <NumberInput value={g.value ?? 0} mixed={g.mixed} min={0} onCommit={(v) => setGeom(k, v)} />
              </Field>
            );
          })}
        </div>
        {bands.size > 1 && <p className="muted small">{t('multi.yRelative')}</p>}
      </Section>

      {textEls.length > 0 && (
        <Section title={allText ? t('props.text') : t('multi.textOf', { n: textEls.length, total: els.length })}>
          <Field label={t('props.font')}>
            <input
              list="font-list-multi"
              defaultValue={font.value ?? ''}
              key={font.value ?? 'mixed'}
              placeholder={font.mixed ? t('multi.several') : ''}
              onBlur={(e) => e.target.value && e.target.value !== font.value && setStyle('fontFamily', e.target.value)}
              onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()}
            />
            <datalist id="font-list-multi">{fonts.map((f) => <option key={f} value={f} />)}</datalist>
          </Field>
          <div className="grid2">
            <Field label={t('props.fontSize')}><NumberInput value={size.value ?? 10} mixed={size.mixed} step={0.5} min={4} onCommit={(v) => setStyle('fontSize', v)} /></Field>
            <Field label={t('props.color')}><ColorInput value={color.value} mixed={color.mixed} onCommit={(v) => setStyle('color', v ?? '#000000')} /></Field>
          </div>
          <div className="row gap">
            <Toggle label={t('props.bold')} checked={!!bold.value} mixed={bold.mixed} onChange={(v) => setStyle('bold', v)} />
            <Toggle label={t('props.italic')} checked={!!italic.value} mixed={italic.mixed} onChange={(v) => setStyle('italic', v)} />
            <Toggle label={t('props.underline')} checked={!!underline.value} mixed={underline.mixed} onChange={(v) => setStyle('underline', v)} />
          </div>
          <div className="grid2">
            <Field label={t('props.alignment')}><Select value={align.value} options={alignOptions()} onChange={(v) => setStyle('align', v)} /></Field>
            <Field label={t('props.vertical')}><Select value={valign.value} options={valignOptions()} onChange={(v) => setStyle('verticalAlign', v)} /></Field>
          </div>
          {exprEls.length > 0 && (
            <Field label={exprEls.length === els.length ? t('props.format') : t('multi.formatOf', { n: exprEls.length })}>
              <Select value={fmt.mixed ? undefined : fmt.value ?? ''} options={formatOptions()} onChange={(v) => setFormat(v)} />
            </Field>
          )}
        </Section>
      )}

      <BarcodeMultiSection els={els} />

      <Section title={t('props.appearance')}>
        <Field label={t('props.background')}><ColorInput value={bg.value} mixed={bg.mixed} allowEmpty onCommit={(v) => setStyle('background', v)} /></Field>
        <div className="grid2">
          <Field label={t('props.borderWidth')}><NumberInput value={bw.value ?? 0} mixed={bw.mixed} step={0.25} min={0} onCommit={(v) => setStyle('borderWidth', v)} /></Field>
          <Field label={t('props.padding')}><NumberInput value={pad.value ?? 0} mixed={pad.mixed} step={0.5} min={0} onCommit={(v) => setStyle('padding', v)} /></Field>
        </div>
        <Field label={t('props.borderColor')}><ColorInput value={bc.value} mixed={bc.mixed} onCommit={(v) => setStyle('borderColor', v ?? '#000000')} /></Field>
      </Section>
    </div>
  );
}

function BandProps({ band }: { band: Band }) {
  const update = useReport((s) => s.update);
  const report = useReport((s) => s.report);
  const queries = report.dataSources.flatMap((d) => d.queries.map((q) => q.name));
  const edit = (field: string, recipe: (b: Draft<Band>) => void) =>
    update((d) => {
      const b = d.bands.find((x) => x.id === band.id);
      if (b) recipe(b);
    }, `${band.id}.${field}`);
  return (
    <div className="props">
      <Section title={t('bandProps.title', { band: bandName(band.type) })}>
        <Field label={t('bandProps.height')}><NumberInput value={band.height} min={1} onCommit={(v) => edit('h', (b) => void (b.height = v))} /></Field>
        {band.type === 'detail' && (
          <Field label={t('props.dataQuery')}>
            <Select value={band.dataSource} options={queries} onChange={(v) => edit('ds', (b) => void (b.dataSource = v))} />
          </Field>
        )}
        {(band.type === 'groupHeader' || band.type === 'groupFooter') && (
          <Field label={t('bandProps.group')}>
            <Select value={band.group} options={(report.groups ?? []).map((g) => g.name)} onChange={(v) => edit('g', (b) => void (b.group = v))} />
          </Field>
        )}
        <Toggle label={t('bandProps.keepTogether')} checked={!!band.keepTogether} onChange={(v) => edit('kt', (b) => void (b.keepTogether = v || undefined))} />
        <Toggle label={t('bandProps.pageBreak')} checked={!!band.pageBreakAfter} onChange={(v) => edit('pb', (b) => void (b.pageBreakAfter = v || undefined))} />
        <Field label={t('props.visibleWhen')}>
          <ExpressionField value={band.visible} placeholder={t('props.always')} onCommit={(v) => edit('vis', (b) => void (b.visible = v))} />
        </Field>
        <p className="muted small">{t('bandProps.count', { n: band.elements.length })}</p>
        <button
          className="danger"
          onClick={async () => {
            if (band.elements.length && !(await dialogs.confirm(t('bandProps.confirmDelete', { n: band.elements.length })))) return;
            update((d) => void (d.bands = d.bands.filter((b) => b.id !== band.id)));
            useUi.getState().select([]);
          }}
        >
          {t('bandProps.delete')}
        </button>
      </Section>
    </div>
  );
}

function ReportProps() {
  const update = useReport((s) => s.update);
  const report = useReport((s) => s.report);
  const m = report.meta;
  const edit = (field: string, recipe: (d: Draft<typeof report>) => void) => update(recipe, `meta.${field}`);
  const size = pageSize(report);
  const existing = new Set(report.bands.map((b) => b.type));
  return (
    <div className="props">
      <Section title={t('report.section')}>
        <Field label={t('report.title')}><TextInput value={m.title} onCommit={(v) => edit('title', (d) => void (d.meta.title = v))} /></Field>
        <Field label={t('report.description')}><TextInput value={m.description ?? ''} onCommit={(v) => edit('desc', (d) => void (d.meta.description = v || undefined))} /></Field>
        <Field label={t('report.author')}><TextInput value={m.author ?? ''} onCommit={(v) => edit('author', (d) => void (d.meta.author = v || undefined))} /></Field>
        <Field label={t('report.locale')} hint={t('report.localeHint')}>
          <Select value={m.locale ?? 'pt-BR'} options={LOCALES}
            onChange={(v) => edit('locale', (d) => void (d.meta.locale = v === 'pt-BR' ? undefined : v))} />
        </Field>
      </Section>
      <Section title={t('report.page')}>
        <div className="grid2">
          <Field label={t('report.paper')}>
            <Select<PaperSize> value={m.paperSize} options={['A4', 'A3', 'A5', 'Letter', 'Legal', 'Custom']}
              onChange={(v) => edit('paper', (d) => { d.meta.paperSize = v; if (v === 'Custom' && !d.meta.customSize) d.meta.customSize = { width: 210, height: 297 }; })} />
          </Field>
          <Field label={t('report.orientation')}>
            <Select value={m.orientation} options={[{ value: 'portrait', label: t('report.portrait') }, { value: 'landscape', label: t('report.landscape') }]}
              onChange={(v) => edit('orient', (d) => void (d.meta.orientation = v))} />
          </Field>
        </div>
        {m.paperSize === 'Custom' && (
          <div className="grid2">
            <Field label={t('report.widthMm')}><NumberInput value={m.customSize?.width ?? 210} min={20} onCommit={(v) => edit('cw', (d) => void (d.meta.customSize = { width: v, height: d.meta.customSize?.height ?? 297 }))} /></Field>
            <Field label={t('bandProps.height')}><NumberInput value={m.customSize?.height ?? 297} min={20} onCommit={(v) => edit('ch', (d) => void (d.meta.customSize = { width: d.meta.customSize?.width ?? 210, height: v }))} /></Field>
          </div>
        )}
        <div className="grid2">
          {(['top', 'bottom', 'left', 'right'] as const).map((k) => (
            <Field key={k} label={t(({ top: 'report.marginTop', bottom: 'report.marginBottom', left: 'report.marginLeft', right: 'report.marginRight' } as const)[k])}>
              <NumberInput value={m.margins[k]} min={0} onCommit={(v) => edit(`m.${k}`, (d) => void (d.meta.margins[k] = v))} />
            </Field>
          ))}
        </div>
        <p className="muted small">
          {t('report.size', { w: size.width, h: size.height, pw: printableWidth(report).toFixed(1) })}
        </p>
      </Section>
      <Section title={t('report.bands')}>
        <div className="btn-grid">
          {SINGLE_BANDS.map((b) => (
            <button key={b} disabled={existing.has(b)} title={existing.has(b) ? t('why.bandExists') : undefined} onClick={() => addBand(b)}>
              {t('report.addBand', { band: bandName(b) })}
            </button>
          ))}
        </div>
        <p className="muted small">{t('report.groupBandsHint')}</p>
      </Section>
    </div>
  );
}
