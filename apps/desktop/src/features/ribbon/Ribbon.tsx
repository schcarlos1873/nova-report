// Ribbon: comandos agrupados por tarefa. Todo comando vem de `state/commands` (o mesmo usado
// pelos atalhos), reflete a seleção atual e explica no tooltip por que está indisponível.
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import type { Align, BandType, ElementType, PaperSize, VerticalAlign } from '../../domain/types';
import { formatOptions } from '../../domain/formats';
import { LOCALES, t, useI18n, useT, type MessageKey } from '../../i18n';
import { useTheme, type ThemePref } from '../../state/theme';
import { findElement, useReport } from '../../state/reportStore';
import { BarcodeGallery } from '../barcode/BarcodeGallery';
import { InsertChartMenu } from './InsertChartMenu';
import { QUICK_SYMBOLOGIES, findSymbology, useSymbologies } from '../../state/barcodes';
import { useUi, type RibbonTab } from '../../state/uiStore';
import * as cmd from '../../state/commands';
import { MIXED, common, hasText, type Mixed } from '../../state/commands';
import { beginDrag, endDrag, type DropPayload } from '../designer/dnd';

const TABS: { id: RibbonTab; label: MessageKey }[] = [
  { id: 'home', label: 'tab.home' },
  { id: 'insert', label: 'tab.insert' },
  { id: 'data', label: 'tab.data' },
  { id: 'layout', label: 'tab.layout' },
  { id: 'view', label: 'tab.view' },
];


const ZOOMS = [0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4];
const FONT_SIZES = [6, 7, 8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36];
const BORDERS = [0, 0.25, 0.5, 0.75, 1, 1.5, 2, 3];

// ---- primitivas

interface BtnProps {
  icon: ReactNode;
  label: string;
  onClick: () => void;
  /** Motivo da indisponibilidade; `undefined` = habilitado. */
  disabled?: string | false;
  shortcut?: string;
  pressed?: Mixed<boolean>;
  large?: boolean;
  /** Mostra só o ícone (o rótulo continua acessível e no tooltip). */
  compact?: boolean;
  /** Torna o botão arrastável (ex.: elementos de Inserir soltos no canvas). */
  drag?: DropPayload;
}

function Btn({ icon, label, onClick, disabled, shortcut, pressed, large, compact, drag }: BtnProps) {
  const tip = [label, shortcut && `(${shortcut})`, drag && !disabled && t('btn.dragHint'), disabled && `— ${disabled}`].filter(Boolean).join(' ');
  const draggable = !!drag && !disabled;
  return (
    <button
      type="button"
      className={`rb-btn${large ? ' large' : ''}${compact ? ' compact' : ''}${pressed === true ? ' on' : ''}${pressed === MIXED ? ' mixed' : ''}`}
      onClick={onClick}
      disabled={!!disabled}
      title={tip}
      aria-label={compact ? label : undefined}
      aria-pressed={pressed === undefined ? undefined : pressed === MIXED ? 'mixed' : pressed}
      draggable={draggable || undefined}
      onDragStart={draggable ? (e) => beginDrag(e, drag) : undefined}
      onDragEnd={draggable ? endDrag : undefined}
    >
      <span className="rb-icon" aria-hidden>{icon}</span>
      {!compact && <span className="rb-label">{label}</span>}
    </button>
  );
}

function Group({ label, children, wide, info }: { label: string; children: ReactNode; wide?: boolean; info?: string }) {
  return (
    <div className={`rb-group${wide ? ' wide' : ''}`} role="group" aria-label={label}>
      {info && <InfoTip text={info} />}
      <div className="rb-group-body">{children}</div>
      <div className="rb-group-label">{label}</div>
    </div>
  );
}

/** Ícone (i) com a explicação em tooltip (também ao focar pelo teclado). */
function InfoTip({ text }: { text: string }) {
  return (
    <span className="rb-info" tabIndex={0} role="img" aria-label={text} title={text}>
      i
    </span>
  );
}

function Stack({ children }: { children: ReactNode }) {
  return <div className="rb-stack">{children}</div>;
}

function Row({ children }: { children: ReactNode }) {
  return <div className="rb-row">{children}</div>;
}

/** Select com estado misto: mostra "—" e só aplica quando o usuário escolhe um valor. */
function MixedSelect<T extends string | number>({
  value,
  options,
  onChange,
  disabled,
  label,
  width,
}: {
  value: Mixed<T>;
  options: { value: T; label: string }[];
  onChange: (v: T) => void;
  disabled?: string | false;
  label: string;
  width?: number;
}) {
  const known = value !== undefined && value !== MIXED && options.some((o) => o.value === value);
  const current = value === undefined || value === MIXED ? '' : String(value);
  return (
    <select
      className="rb-select"
      style={width ? { width } : undefined}
      aria-label={label}
      title={disabled ? `${label} — ${disabled}` : value === MIXED ? t('select.mixed', { label }) : label}
      disabled={!!disabled}
      value={current}
      onChange={(e) => {
        const o = options.find((x) => String(x.value) === e.target.value);
        if (o) onChange(o.value);
      }}
    >
      {(value === MIXED || value === undefined) && <option value="">{value === MIXED ? '—' : ''}</option>}
      {!known && current !== '' && <option value={current}>{current}</option>}
      {options.map((o) => <option key={String(o.value)} value={String(o.value)}>{o.label}</option>)}
    </select>
  );
}

function ColorBtn({ value, onChange, disabled, label, icon, allowEmpty }: {
  value: Mixed<string>;
  onChange: (v?: string) => void;
  disabled?: string | false;
  label: string;
  icon: ReactNode;
  allowEmpty?: boolean;
}) {
  const hex = typeof value === 'string' ? value : '#000000';
  const tip = disabled ? `${label} — ${disabled}` : value === MIXED ? t('color.mixed', { label }) : `${label}: ${value ?? t('color.none')}`;
  return (
    <span className={`rb-color${disabled ? ' disabled' : ''}`} title={tip}>
      <label>
        <span className="rb-icon" aria-hidden>{icon}</span>
        <span className={`rb-swatch${value === MIXED ? ' mixed' : ''}${!value ? ' empty' : ''}`} style={typeof value === 'string' ? { background: value } : undefined} />
        <input type="color" aria-label={label} disabled={!!disabled} value={hex} onChange={(e) => onChange(e.target.value.toUpperCase())} />
      </label>
      {allowEmpty && (
        <button type="button" className="rb-clear" disabled={!!disabled || !value} aria-label={t('color.remove', { label: label.toLowerCase() })} title={t('color.remove', { label: label.toLowerCase() })} onClick={() => onChange(undefined)}>
          ⌀
        </button>
      )}
    </span>
  );
}

function NumberBox({ value, onCommit, label, min = 0, step = 1, disabled }: {
  value: number;
  onCommit: (v: number) => void;
  label: string;
  min?: number;
  step?: number;
  disabled?: string | false;
}) {
  const [v, setV] = useState(String(value));
  useEffect(() => setV(String(value)), [value]);
  const commit = () => {
    const n = Number(v.replace(',', '.'));
    if (Number.isFinite(n) && n >= min && n !== value) onCommit(n);
    else setV(String(value));
  };
  return (
    <label className="rb-num" title={disabled ? `${label} — ${disabled}` : label}>
      <span>{label}</span>
      <input type="number" value={v} min={min} step={step} disabled={!!disabled} onChange={(e) => setV(e.target.value)} onBlur={commit}
        onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()} />
    </label>
  );
}

// ---- menu Arquivo

function FileMenu({ onClose }: { onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const recent = cmd.recentFiles();
  useEffect(() => {
    ref.current?.querySelector('button')?.focus();
    const onDown = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && onClose();
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && onClose();
    window.addEventListener('mousedown', onDown);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('mousedown', onDown);
      window.removeEventListener('keydown', onKey);
    };
  }, [onClose]);
  const run = (f: () => unknown) => () => {
    onClose();
    f();
  };
  return (
    <div className="file-menu" ref={ref} role="menu" aria-label={t('tab.file')}>
      <div className="file-actions">
        <button role="menuitem" onClick={run(cmd.newReport)}><span aria-hidden>🗋</span> {t('file.new')} <kbd>⌘N</kbd></button>
        <button role="menuitem" onClick={run(() => cmd.openReport())}><span aria-hidden>📂</span> {t('file.open')} <kbd>⌘O</kbd></button>
        <hr />
        <button role="menuitem" onClick={run(() => cmd.save(false))}><span aria-hidden>💾</span> {t('file.save')} <kbd>⌘S</kbd></button>
        <button role="menuitem" onClick={run(() => cmd.save(true))}><span aria-hidden>🖫</span> {t('file.saveAs')} <kbd>⇧⌘S</kbd></button>
        <hr />
        <button role="menuitem" onClick={run(() => useUi.getState().set({ mode: 'preview' }))}><span aria-hidden>⇪</span> {t('file.export')}</button>
      </div>
      <div className="file-recent">
        <h4>{t('file.recent')}</h4>
        {recent.length === 0 && <p className="muted small">{t('file.noRecent')}</p>}
        {recent.map((p) => (
          <button key={p} role="menuitem" className="recent" title={p} onClick={run(() => cmd.openReport(p))}>
            <strong>{p.split(/[\\/]/).pop()}</strong>
            <span className="muted small">{p.replace(/[\\/][^\\/]*$/, '')}</span>
          </button>
        ))}
      </div>
    </div>
  );
}

// ---- Ribbon

export function Ribbon() {
  const report = useReport((s) => s.report);
  const filePath = useReport((s) => s.filePath);
  const dirty = useReport((s) => s.dirty);
  const canUndo = useReport((s) => s.past.length > 0);
  const canRedo = useReport((s) => s.future.length > 0);
  const ui = useUi();
  const tr = useT();
  const WHY = {
    design: tr('why.design'),
    noSel: tr('why.noSel'),
    noText: tr('why.noText'),
    noExpr: tr('why.noExpr'),
    two: tr('why.two'),
    three: tr('why.three'),
    clipboard: tr('why.clipboard'),
  };
  const [fileOpen, setFileOpen] = useState(false);
  const tabRefs = useRef<(HTMLButtonElement | null)[]>([]);

  const els = useMemo(
    () => ui.selectedIds.map((id) => findElement(report, id)?.element).filter((e) => !!e),
    [report, ui.selectedIds],
  );
  const textEls = els.filter(hasText);
  const exprEls = els.filter((e) => e.type === 'expression');
  const design = ui.mode === 'design';
  const off = (cond: boolean, why: string) => (!design ? WHY.design : cond ? false : why);
  const sel = off(els.length > 0, WHY.noSel);
  const txt = off(textEls.length > 0, textEls.length || els.length ? WHY.noText : WHY.noSel);
  const two = off(els.length >= 2, WHY.two);
  const s = <T,>(get: (st: (typeof els)[number]['style']) => T) => common(textEls, (e) => get(e.style));
  const sAll = <T,>(get: (st: (typeof els)[number]['style']) => T) => common(els, (e) => get(e.style));
  const fonts = ui.info?.fonts ?? [];
  const fontFamily = s((x) => x.fontFamily);
  const [fontDraft, setFontDraft] = useState('');
  useEffect(() => setFontDraft(typeof fontFamily === 'string' ? fontFamily : ''), [fontFamily]);

  const bandTypes = new Set(report.bands.map((b) => b.type));
  const selectedBand = report.bands.find((b) => b.id === ui.selectedBandId);
  const m = report.meta;
  const fileName = filePath?.split(/[\\/]/).pop() ?? tr('top.untitled');
  const errors = ui.issues.filter((i) => i.severity === 'error').length;

  const onTabKey = (e: React.KeyboardEvent, i: number) => {
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const n = (i + d + TABS.length) % TABS.length;
    ui.set({ ribbonTab: TABS[n].id });
    tabRefs.current[n]?.focus();
  };

  const insertTools: { type: ElementType; icon: string; label: string }[] = (
    [['label', 'T'], ['expression', 'ƒx'], ['table', '▦'], ['matrix', '⊞'], ['image', '🖼'], ['line', '╱'], ['rectangle', '▭']] as [ElementType, string][]
  ).map(([type, icon]) => ({ type, icon, label: tr(`element.${type}` as MessageKey) }));
  const bandLabel = (b: BandType) => tr(`band.${b}` as MessageKey);
  const bandBtn = (b: BandType, icon: string) => (
    <Btn key={b} icon={icon} label={bandLabel(b)} onClick={() => cmd.addBand(b)}
      disabled={off(!bandTypes.has(b), tr('why.bandExists'))} />
  );
  const theme = useTheme();
  const i18n = useI18n();

  return (
    <header className={`ribbon${ui.ribbonCollapsed ? ' collapsed' : ''}`}>
      <div className="rb-top">
        <span className="logo" aria-hidden>N</span>
        <div className="rb-quick" role="toolbar" aria-label={tr('top.quickAccess')}>
          <Btn compact icon="💾" label={tr('file.save')} shortcut="⌘S" onClick={() => cmd.save(false)} />
          <Btn compact icon="↶" label={tr('top.undo')} shortcut="⌘Z" onClick={useReport.getState().undo} disabled={!canUndo && tr('top.nothingUndo')} />
          <Btn compact icon="↷" label={tr('top.redo')} shortcut="⇧⌘Z" onClick={useReport.getState().redo} disabled={!canRedo && tr('top.nothingRedo')} />
        </div>
        <nav className="rb-tabs" role="tablist" aria-label="Ribbon">
          <button
            type="button"
            className={`rb-tab file${fileOpen ? ' active' : ''}`}
            aria-haspopup="menu"
            aria-expanded={fileOpen}
            onClick={() => setFileOpen((v) => !v)}
          >
            {tr('tab.file')}
          </button>
          {TABS.map((t, i) => (
            <button
              key={t.id}
              ref={(el) => void (tabRefs.current[i] = el)}
              type="button"
              role="tab"
              aria-selected={ui.ribbonTab === t.id}
              tabIndex={ui.ribbonTab === t.id ? 0 : -1}
              className={`rb-tab${ui.ribbonTab === t.id ? ' active' : ''}`}
              onClick={() => ui.set({ ribbonTab: t.id, ribbonCollapsed: false })}
              onDoubleClick={() => ui.set({ ribbonCollapsed: !ui.ribbonCollapsed })}
              onKeyDown={(e) => onTabKey(e, i)}
            >
              {tr(t.label)}
            </button>
          ))}
        </nav>
        <span className="rb-doc" title={filePath ?? tr('top.unsavedTip')}>
          {fileName}
          {dirty && <span className="dirty"> · {tr('top.dirty')}</span>}
        </span>
        <div className="mode-switch" role="group" aria-label={tr('top.mode')}>
          <button type="button" className={design ? 'active' : ''} aria-pressed={design} onClick={() => ui.set({ mode: 'design' })}>{tr('top.design')}</button>
          <button type="button" className={!design ? 'active' : ''} aria-pressed={!design} onClick={() => ui.set({ mode: 'preview' })} title={tr('top.previewTip')}>{tr('top.preview')}</button>
        </div>
        <Btn compact icon={ui.ribbonCollapsed ? '⌄' : '⌃'} label={ui.ribbonCollapsed ? tr('top.expand') : tr('top.collapse')} shortcut="⌃F1"
          onClick={() => ui.set({ ribbonCollapsed: !ui.ribbonCollapsed })} />
        {fileOpen && <FileMenu onClose={() => setFileOpen(false)} />}
      </div>

      {!ui.ribbonCollapsed && (
        <div className="rb-panel" role="tabpanel" aria-label={tr(TABS.find((x) => x.id === ui.ribbonTab)?.label ?? 'tab.home')}>
          {ui.ribbonTab === 'home' && (
            <>
              <Group label={tr('home.views')}>
                <Btn large icon={design ? '▶' : '✎'} label={design ? tr('home.run') : tr('top.design')} shortcut="⌘P" onClick={cmd.toggleMode} />
              </Group>
              <Group label={tr('home.clipboard')}>
                <Btn large icon="📋" label={tr('home.paste')} shortcut="⌘V" onClick={cmd.paste} disabled={off(ui.clipboard.length > 0, WHY.clipboard)} />
                <Stack>
                  <Btn icon="✂" label={tr('home.cut')} shortcut="⌘X" onClick={cmd.cutSelection} disabled={sel} />
                  <Btn icon="⧉" label={tr('home.copy')} shortcut="⌘C" onClick={cmd.copySelection} disabled={sel} />
                  <Btn icon="⊕" label={tr('home.duplicate')} shortcut="⌘D" onClick={cmd.duplicate} disabled={sel} />
                </Stack>
                <Stack>
                  <Btn icon="✕" label={tr('home.delete')} shortcut="Del" onClick={cmd.deleteSelection} disabled={sel} />
                  <Btn icon="⬚" label={tr('home.selectAll')} shortcut="⌘A" onClick={cmd.selectAll} disabled={off(true, '')} />
                </Stack>
              </Group>
              <Group label={tr('home.font')} wide>
                <Row>
                  <input
                    className="rb-font"
                    list="rb-font-list"
                    aria-label={tr('home.font')}
                    placeholder={fontFamily === MIXED ? tr('home.fontMixed') : tr('home.font')}
                    title={txt ? `${tr('home.font')} — ${txt}` : tr('home.font')}
                    disabled={!!txt}
                    value={fontDraft}
                    onChange={(e) => setFontDraft(e.target.value)}
                    onBlur={() => fontDraft && fontDraft !== fontFamily && cmd.setStyle('fontFamily', fontDraft)}
                    onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()}
                  />
                  <datalist id="rb-font-list">{fonts.map((f) => <option key={f} value={f} />)}</datalist>
                  <MixedSelect label={tr('home.fontSize')} width={58} value={s((x) => x.fontSize)} disabled={txt}
                    options={FONT_SIZES.map((n) => ({ value: n, label: String(n) }))} onChange={(v) => cmd.setStyle('fontSize', v)} />
                </Row>
                <Row>
                  <Btn compact icon={<b>N</b>} label={tr('home.bold')} pressed={s((x) => x.bold)} disabled={txt} onClick={() => cmd.setStyle('bold', s((x) => x.bold) !== true)} />
                  <Btn compact icon={<i>I</i>} label={tr('home.italic')} pressed={s((x) => x.italic)} disabled={txt} onClick={() => cmd.setStyle('italic', s((x) => x.italic) !== true)} />
                  <Btn compact icon={<u>S</u>} label={tr('home.underline')} pressed={s((x) => x.underline)} disabled={txt} onClick={() => cmd.setStyle('underline', s((x) => x.underline) !== true)} />
                  <ColorBtn icon={<span className="rb-a">A</span>} label={tr('home.fontColor')} value={s((x) => x.color)} disabled={txt} onChange={(v) => cmd.setStyle('color', v ?? '#000000')} />
                  <Btn compact icon="A⁺" label={tr('home.fontGrow')} onClick={() => cmd.stepFontSize(1)} disabled={txt} />
                  <Btn compact icon="A⁻" label={tr('home.fontShrink')} onClick={() => cmd.stepFontSize(-1)} disabled={txt} />
                </Row>
              </Group>
              <Group label={tr('home.paragraph')}>
                <Row>
                  {([['left', '⫷', tr('home.alignLeft')], ['center', '≡', tr('home.alignCenter')], ['right', '⫸', tr('home.alignRight')], ['justify', '☰', tr('home.alignJustify')]] as [Align, string, string][]).map(([a, icon, label]) => {
                    const v = s((x) => x.align);
                    return <Btn key={a} compact icon={icon} label={label} disabled={txt} pressed={v === MIXED ? MIXED : v === a} onClick={() => cmd.setStyle('align', a)} />;
                  })}
                </Row>
                <Row>
                  {([['top', '⤒', tr('home.valignTop')], ['middle', '↕', tr('home.valignMiddle')], ['bottom', '⤓', tr('home.valignBottom')]] as [VerticalAlign, string, string][]).map(([a, icon, label]) => {
                    const v = s((x) => x.verticalAlign);
                    return <Btn key={a} compact icon={icon} label={label} disabled={txt} pressed={v === MIXED ? MIXED : v === a} onClick={() => cmd.setStyle('verticalAlign', a)} />;
                  })}
                  {(() => {
                    const growable = els.filter((e) => e.type === 'label' || e.type === 'expression');
                    const v = common(growable, (e) => !!e.canGrow);
                    return (
                      <Btn compact icon="↵" label={tr('home.wrap')} pressed={v} disabled={off(growable.length > 0, WHY.noText)}
                        onClick={() => cmd.editSelection('grow', (e) => void (e.canGrow = v !== true || undefined), (e) => e.type === 'label' || e.type === 'expression')} />
                    );
                  })()}
                </Row>
              </Group>
              <Group label={tr('home.borderFill')}>
                <Row>
                  <MixedSelect label={tr('home.borderWidth')} width={92} value={sAll((x) => x.borderWidth)} disabled={sel}
                    options={BORDERS.map((n) => ({ value: n, label: n ? `${n} pt` : tr('home.noBorder') }))} onChange={(v) => cmd.setStyle('borderWidth', v)} />
                  <ColorBtn icon="▢" label={tr('home.borderColor')} value={sAll((x) => x.borderColor)} disabled={sel} onChange={(v) => cmd.setStyle('borderColor', v ?? '#000000')} />
                </Row>
                <Row>
                  <ColorBtn icon="◧" label={tr('home.fill')} allowEmpty value={sAll((x) => x.background)} disabled={sel} onChange={(v) => cmd.setStyle('background', v)} />
                </Row>
              </Group>
              <Group label={tr('home.number')}>
                <MixedSelect label={tr('home.format')} width={140} value={common(exprEls, (e) => (e.type === 'expression' ? e.format ?? '' : ''))}
                  disabled={off(exprEls.length > 0, WHY.noExpr)} options={formatOptions()} onChange={(v) => cmd.setFormat(v)} />
                <Row>
                  <Btn compact icon="R$" label={tr('home.currency')} disabled={off(exprEls.length > 0, WHY.noExpr)} onClick={() => cmd.setFormat('currency:BRL')} />
                  <Btn compact icon="%" label={tr('home.percent')} disabled={off(exprEls.length > 0, WHY.noExpr)} onClick={() => cmd.setFormat('percent:1')} />
                  <Btn compact icon=",00" label={tr('home.decimal2')} disabled={off(exprEls.length > 0, WHY.noExpr)} onClick={() => cmd.setFormat('number:2')} />
                </Row>
              </Group>
              <Group label={tr('home.arrange')}>
                <Stack>
                  <Btn icon="⇤" label={tr('home.lefts')} onClick={() => cmd.arrange('left')} disabled={two} />
                  <Btn icon="⇥" label={tr('home.rights')} onClick={() => cmd.arrange('right')} disabled={two} />
                  <Btn icon="⇹" label={tr('home.centers')} onClick={() => cmd.arrange('centerH')} disabled={two} />
                </Stack>
                <Stack>
                  <Btn icon="⤒" label={tr('home.tops')} onClick={() => cmd.arrange('top')} disabled={two} />
                  <Btn icon="⤓" label={tr('home.bottoms')} onClick={() => cmd.arrange('bottom')} disabled={two} />
                  <Btn icon="↔" label={tr('home.distribute')} onClick={() => cmd.arrange('distributeH')} disabled={off(els.length >= 3, WHY.three)} />
                </Stack>
                <Stack>
                  <Btn icon="⬌" label={tr('home.sameWidth')} onClick={() => cmd.arrange('sameWidth')} disabled={two} />
                  <Btn icon="⬍" label={tr('home.sameHeight')} onClick={() => cmd.arrange('sameHeight')} disabled={two} />
                  <Btn icon="↕" label={tr('home.distributeV')} onClick={() => cmd.arrange('distributeV')} disabled={off(els.length >= 3, WHY.three)} />
                </Stack>
              </Group>
            </>
          )}

          {ui.ribbonTab === 'insert' && (
            <>
              <Group
                label={tr('insert.elements')}
                info={tr('insert.info', { band: selectedBand ? bandLabel(selectedBand.type) : tr('insert.selectedBand') })}
              >
                {insertTools.map((t) => (
                  <Btn key={t.type} large icon={t.icon} label={t.label} onClick={() => cmd.insertElement(t.type)}
                    drag={{ elementType: t.type, label: t.label }}
                    disabled={off(true, '')} />
                ))}
                <InsertChartMenu disabled={!design} />
              </Group>
              <BarcodeGroup />
              <Group label={tr('insert.bands')}>
                <Stack>
                  {bandBtn('reportHeader', '▤')}
                  {bandBtn('pageHeader', '▔')}
                  {bandBtn('detail', '☰')}
                </Stack>
                <Stack>
                  {bandBtn('pageFooter', '▁')}
                  {bandBtn('reportFooter', '▥')}
                  <Btn icon="⧉" label={tr('insert.groupBands')} onClick={cmd.addGroup} disabled={off(true, '')} />
                </Stack>
              </Group>
            </>
          )}

          {ui.ribbonTab === 'data' && (
            <>
              <Group label={tr('data.sources')}>
                <Btn large icon="🗄" label={tr('data.newSource')} onClick={cmd.addDataSource} />
                <Btn large icon="🔌" label={tr('data.connections')} onClick={cmd.openConnections} />
              </Group>
              <Group label={tr('data.fields')}>
                <Btn large icon="⟳" label={tr('data.refreshFields')} onClick={cmd.refreshAllFields}
                  disabled={report.dataSources.some((d) => d.queries.length) ? false : tr('why.noQuery')} />
                <Btn large icon="☷" label={tr('data.reportData')} onClick={() => ui.set({ showLeft: true, mode: 'design' })} />
              </Group>
              <Group label={tr('data.report')}>
                <Stack>
                  <Btn icon="ⓟ" label={tr('data.newParameter')} onClick={cmd.newParameter} />
                  <Btn icon="⧉" label={tr('data.newGroup')} onClick={cmd.addGroup} disabled={off(true, '')} />
                </Stack>
              </Group>
              <Group label={tr('data.validation')}>
                <Btn large icon={errors ? '✖' : '✔'} label={errors ? tr('data.errors', { n: errors }) : tr('data.validate')} pressed={ui.showIssues}
                  onClick={() => ui.set({ showIssues: !ui.showIssues })} />
              </Group>
            </>
          )}

          {ui.ribbonTab === 'layout' && (
            <>
              <Group label={tr('layout.page')}>
                <Stack>
                  <MixedSelect<PaperSize> label={tr('layout.paper')} width={92} value={m.paperSize}
                    options={(['A4', 'A3', 'A5', 'Letter', 'Legal', 'Custom'] as PaperSize[]).map((p) => ({ value: p, label: p === 'Custom' ? tr('layout.custom') : p }))}
                    onChange={(v) => useReport.getState().update((d) => {
                      d.meta.paperSize = v;
                      if (v === 'Custom' && !d.meta.customSize) d.meta.customSize = { width: 210, height: 297 };
                    })} />
                  <Row>
                    <Btn icon="▯" label={tr('layout.portrait')} pressed={m.orientation === 'portrait'} onClick={() => useReport.getState().update((d) => void (d.meta.orientation = 'portrait'))} />
                    <Btn icon="▭" label={tr('layout.landscape')} pressed={m.orientation === 'landscape'} onClick={() => useReport.getState().update((d) => void (d.meta.orientation = 'landscape'))} />
                  </Row>
                </Stack>
              </Group>
              <Group label={tr('layout.margins')}>
                <div className="rb-grid2">
                  {(['top', 'bottom', 'left', 'right'] as const).map((k) => (
                    <NumberBox key={k} label={tr(({ top: 'layout.marginTop', bottom: 'layout.marginBottom', left: 'layout.marginLeft', right: 'layout.marginRight' } as const)[k])} value={m.margins[k]}
                      onCommit={(v) => useReport.getState().update((d) => void (d.meta.margins[k] = v), `meta.m.${k}`)} />
                  ))}
                </div>
              </Group>
              <Group label={tr('layout.band')}>
                <NumberBox label={tr('layout.bandHeight')} min={1} step={0.5} value={selectedBand?.height ?? 0}
                  disabled={!design ? WHY.design : !selectedBand && tr('why.selectBand')}
                  onCommit={(v) => useReport.getState().update((d) => {
                    const b = d.bands.find((x) => x.id === selectedBand?.id);
                    if (b) b.height = v;
                  }, `${selectedBand?.id}.h`)} />
              </Group>
              <Group label={tr('layout.rowStyle')}>
                <Btn large icon="▤" label={tr('layout.zebra')} onClick={() => cmd.zebraDetail()}
                  disabled={off(bandTypes.has('detail'), tr('why.noDetail'))} />
              </Group>
            </>
          )}

          {ui.ribbonTab === 'view' && (
            <>
              <Group label={tr('view.zoom')}>
                <Btn large icon="🔍" label="100%" shortcut="⌘0" onClick={() => cmd.setZoom(1)} disabled={off(true, '')} />
                <Stack>
                  <MixedSelect label={tr('view.zoom')} width={76} value={ui.zoom} disabled={off(true, '')}
                    options={ZOOMS.map((z) => ({ value: z, label: `${Math.round(z * 100)}%` }))} onChange={cmd.setZoom} />
                  <Row>
                    <Btn compact icon="−" label={tr('view.zoomOut')} shortcut="⌘−" onClick={cmd.zoomOut} disabled={off(true, '')} />
                    <Btn compact icon="+" label={tr('view.zoomIn')} shortcut="⌘+" onClick={cmd.zoomIn} disabled={off(true, '')} />
                  </Row>
                </Stack>
              </Group>
              <Group label={tr('view.grid')}>
                <Stack>
                  <Btn icon="#" label={tr('view.showGrid')} pressed={ui.showGrid} onClick={() => ui.set({ showGrid: !ui.showGrid })} disabled={off(true, '')} />
                  <Btn icon="⌗" label={tr('view.snap')} pressed={ui.snapToGrid} onClick={() => ui.set({ snapToGrid: !ui.snapToGrid })} disabled={off(true, '')} />
                  <MixedSelect label={tr('view.gridSize')} width={76} value={ui.gridMm} disabled={off(true, '')}
                    options={[0.5, 1, 2, 2.5, 5].map((g) => ({ value: g, label: `${g} mm` }))} onChange={(v) => ui.set({ gridMm: v })} />
                </Stack>
              </Group>
              <Group label={tr('view.panels')}>
                <Stack>
                  <Btn icon="◧" label={tr('view.panelData')} pressed={ui.showLeft} onClick={() => ui.set({ showLeft: !ui.showLeft })} disabled={off(true, '')} />
                  <Btn icon="◨" label={tr('view.panelProps')} pressed={ui.showRight} onClick={() => ui.set({ showRight: !ui.showRight })} disabled={off(true, '')} />
                </Stack>
              </Group>
              <Group label={tr('view.appearance')}>
                <Stack>
                  <Row>
                    {([['system', '◐', 'view.themeSystem'], ['light', '☀', 'view.themeLight'], ['dark', '☾', 'view.themeDark']] as [ThemePref, string, MessageKey][]).map(([p, icon, key]) => (
                      <Btn key={p} icon={icon} label={tr(key)} pressed={theme.pref === p} onClick={() => theme.setPref(p)} />
                    ))}
                  </Row>
                  <MixedSelect label={tr('view.language')} width={150} value={i18n.locale} options={LOCALES} onChange={i18n.setLocale} />
                </Stack>
              </Group>
            </>
          )}
        </div>
      )}
    </header>
  );
}

/** Inserir › Códigos de barras: atalhos das simbologias mais usadas + galeria completa. */
function BarcodeGroup() {
  const symbologies = useSymbologies();
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  const quick = QUICK_SYMBOLOGIES.map((q) => ({ ...q, desc: findSymbology(symbologies, q) }));
  const tr = useT();
  return (
    <Group label={tr('barcode.group')} info={tr('barcode.info')}>
      {quick.map((q) => (
        <Btn key={q.id} large icon={q.icon} label={q.label}
          onClick={() => q.desc && cmd.insertBarcode(q.desc)}
          drag={q.desc ? { barcode: q.desc, label: q.label } : undefined}
          disabled={q.desc ? undefined : tr('why.barcodeUnavailable')} />
      ))}
      <button
          type="button"
          className="rb-btn large"
          aria-haspopup="dialog"
          aria-expanded={!!anchor}
          title={tr('barcode.moreTip')}
          data-action="barcode-gallery"
          onClick={(e) => setAnchor(anchor ? null : e.currentTarget)}
        >
          <span className="rb-icon">⋯</span>
          <span className="rb-label">{tr('barcode.more')}</span>
        </button>
      <Btn large icon="🧩" label={tr('barcode.extensions')} onClick={() => useUi.getState().set({ showExtensions: true })} />
      {anchor && <BarcodeGallery anchor={anchor} onClose={() => setAnchor(null)} />}
    </Group>
  );
}
