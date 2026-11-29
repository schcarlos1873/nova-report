// Propriedades do código de barras (SRS RF-BC-EL-02..08, HRT, ROT; mockup aprovado, fluxo 2).
// As opções específicas são geradas do `inputSchema` da extensão.
import type { Draft } from 'immer';
import type { BarcodeSpec, JsonSchema, ReportElement, SymbologyDescriptor } from '../../domain/types';
import { ColorInput, Field, NumberInput, Section, Select, TextInput, Toggle } from '../../components/ui';
import { CATEGORY_ORDER, findSymbology, sampleValue, useBarcodePreview, useSymbologies } from '../../state/barcodes';
import { MIXED, common, editSelection } from '../../state/commands';
import { useUi } from '../../state/uiStore';
import { ExpressionField } from '../properties/ExpressionEditor';
import { t } from '../../i18n';

type BarcodeEl = Extract<ReportElement, { type: 'barcode' }>;
type Edit = (field: string, recipe: (el: Draft<ReportElement>) => void) => void;

const sizeModes = () =>
  [
    { value: 'xdim', label: t('bc.sizeXdim') },
    { value: 'fit', label: t('bc.sizeFit') },
    { value: 'stretch', label: t('bc.sizeStretch') },
  ] as const;
const ROTATIONS = [
  { value: '0', label: '0°' },
  { value: '90', label: '90°' },
  { value: '180', label: '180°' },
  { value: '270', label: '270°' },
];
const NO_FONTS: string[] = [];
/** Opções controladas por outras seções (não aparecem no formulário genérico). */
const MANAGED = new Set(['show-hrt', 'height']); // height: as barras ocupam a altura da caixa (T-08)

const isLinear = (s?: Pick<SymbologyDescriptor, 'category'>) => !s || s.category === 'linear' || s.category === 'postal';

/** Seção principal: simbologia, dados e validação ao vivo. */
export function BarcodeMain({ el, edit }: { el: BarcodeEl; edit: Edit }) {
  const symbologies = useSymbologies();
  const desc = findSymbology(symbologies, el.symbology);
  const { preview, error, loading } = useBarcodePreview(el, 300);
  const bc = (field: string, recipe: (b: Draft<BarcodeEl>) => void) =>
    edit(field, (e) => {
      if (e.type === 'barcode') recipe(e);
    });
  const kind = el.valueKind ?? 'text';

  const changeSymbology = (key: string) => {
    const next = symbologies.find((s) => `${s.extension}/${s.id}` === key);
    if (!next) return;
    bc('symbology', (b) => {
      const wasLinear = isLinear(desc);
      b.symbology = { extension: next.extension, id: next.id };
      b.options = undefined; // opções são específicas de cada simbologia
      if (kind === 'text') b.value = sampleValue(next.id);
      if (!next.supportsCircular && b.layout?.kind === 'circular') b.layout = undefined;
      if (wasLinear && !isLinear(next)) {
        b.size = { mode: 'fit' };
        b.hrt = { ...b.hrt, show: false };
        const side = Math.min(b.width, b.height, 25);
        b.width = Math.max(side, 15);
        b.height = Math.max(side, 15);
      } else if (!wasLinear && isLinear(next)) {
        b.size = undefined;
        b.hrt = { ...b.hrt, show: next.supportsHrt };
        b.width = Math.max(b.width, 40);
        b.height = Math.min(Math.max(b.height, 10), 20);
      }
    });
  };

  const message = error ?? (preview && !preview.valid ? preview.warnings[0] : undefined);
  const warnings = preview?.valid ? preview.warnings : [];

  return (
    <>
      <Field label={t('bc.symbology')} hint={desc ? t('bc.symbologyHint', { standard: desc.standard ?? '', extension: desc.extension }) : undefined}>
        <select
          aria-label={t('bc.symbology')}
          value={`${el.symbology.extension}/${el.symbology.id}`}
          onChange={(e) => changeSymbology(e.target.value)}
        >
          {!desc && <option value={`${el.symbology.extension}/${el.symbology.id}`}>{t('bc.unavailable', { id: el.symbology.id, extension: el.symbology.extension })}</option>}
          {CATEGORY_ORDER.map((c) => {
            const items = symbologies.filter((s) => s.category === c);
            return items.length ? (
              <optgroup key={c} label={t(`cat.${c}`)}>
                {items.map((s) => (
                  <option key={`${s.extension}/${s.id}`} value={`${s.extension}/${s.id}`}>
                    {s.label}{s.experimental ? ` ${t('bc.experimental')}` : ''}
                  </option>
                ))}
              </optgroup>
            ) : null;
          })}
        </select>
      </Field>

      <Field label={t('bc.data')}>
        <div className="seg" role="group" aria-label={t('bc.dataSource')}>
          <button type="button" aria-pressed={kind === 'text'} onClick={() => kind !== 'text' && bc('valueKind', (b) => {
            b.valueKind = 'text';
            b.value = sampleValue(b.symbology.id);
          })}>{t('bc.fixedText')}</button>
          <button type="button" aria-pressed={kind === 'expression'} onClick={() => kind !== 'expression' && bc('valueKind', (b) => {
            b.valueKind = 'expression';
            b.value = 'Fields.campo';
          })}>{t('bc.fieldExpr')}</button>
        </div>
        {kind === 'text' ? (
          <TextInput value={el.value} mono onCommit={(v) => bc('value', (b) => void (b.value = v))} />
        ) : (
          <ExpressionField value={el.value} onCommit={(v) => bc('value', (b) => void (b.value = v ?? ''))} />
        )}
      </Field>
      <div role="status" aria-live="polite" className="bc-status">
        {loading && !preview && <span className="muted small">{t('bc.validating')}</span>}
        {message && <span className="inline-err">{message}</span>}
        {!message && preview?.valid && (
          <span className="inline-ok">
            {preview.sample ? t('bc.validSample', { sample: sampleValue(el.symbology.id) }) : t('bc.valid')}
          </span>
        )}
        {warnings.map((w) => <span key={w} className="inline-warn">{w}</span>)}
      </div>
    </>
  );
}

/** Seções adicionais: texto legível, tamanho e layout, opções da simbologia, cores. */
export function BarcodeSections({ el, edit }: { el: BarcodeEl; edit: Edit }) {
  const symbologies = useSymbologies();
  const fonts = useUi((s) => s.info?.fonts) ?? NO_FONTS;
  const desc = findSymbology(symbologies, el.symbology);
  const linear = isLinear(desc);
  const bc = (field: string, recipe: (b: Draft<BarcodeEl>) => void) =>
    edit(field, (e) => {
      if (e.type === 'barcode') recipe(e);
    });
  const hrt = el.hrt ?? { show: true };
  const mode = el.size?.mode ?? 'xdim';
  const layout = el.layout ?? { kind: 'linear' as const };
  const showHrtSection = linear && (desc?.supportsHrt ?? true);

  return (
    <>
      {showHrtSection && (
        <Section title={t('bc.hrtSection')}>
          <Toggle label={t('bc.hrtShow')} checked={hrt.show !== false}
            onChange={(v) => bc('hrt.show', (b) => void (b.hrt = { ...b.hrt, show: v }))} />
          {hrt.show !== false && (
            <>
              <div className="grid2">
                <Field label={t('bc.hrtPosition')}>
                  <Select value={hrt.position ?? 'below'} options={[{ value: 'below', label: t('bc.below') }, { value: 'above', label: t('bc.above') }]}
                    onChange={(v) => bc('hrt.pos', (b) => void (b.hrt = { ...b.hrt, position: v === 'below' ? undefined : v }))} />
                </Field>
                <Field label={t('bc.hrtSize')} hint={t('bc.hrtSizeHint')}>
                  <NumberInput value={hrt.fontSize ?? 0} min={0} step={0.5}
                    onCommit={(v) => bc('hrt.size', (b) => void (b.hrt = { ...b.hrt, fontSize: v > 0 ? v : undefined }))} />
                </Field>
              </div>
              <Field label={t('bc.font')}>
                <input list="bc-font-list" value={hrt.fontFamily ?? ''} placeholder={t('bc.fontDefault')}
                  onChange={(e) => bc('hrt.font', (b) => void (b.hrt = { ...b.hrt, fontFamily: e.target.value || undefined }))} />
                <datalist id="bc-font-list">{fonts.map((f) => <option key={f} value={f} />)}</datalist>
              </Field>
              <Field label={t('bc.altText')} hint={t('bc.altTextHint')}>
                <ExpressionField value={hrt.text} placeholder={t('bc.altTextPlaceholder')}
                  onCommit={(v) => bc('hrt.text', (b) => void (b.hrt = { ...b.hrt, text: v }))} />
              </Field>
            </>
          )}
        </Section>
      )}

      <Section title={t('bc.sizeSection')}>
        <div className="grid2">
          <Field label={t('bc.sizeMode')}>
            <Select value={mode} options={sizeModes().map((m) => ({ ...m }))}
              onChange={(v) => bc('size.mode', (b) => void (b.size = { ...b.size, mode: v === 'xdim' ? undefined : v }))} />
          </Field>
          <Field label={t('bc.rotation')}>
            <Select value={String(el.rotation ?? 0)} options={ROTATIONS}
              onChange={(v) => bc('rotation', (b) => void (b.rotation = (Number(v) || undefined) as BarcodeSpec['rotation']))} />
          </Field>
        </div>
        {mode === 'xdim' && (
          <Field label={t('bc.xdim')} hint={`${t('bc.xdimHint')}${desc?.minXdim ? t('bc.xdimMin', { min: desc.minXdim }) : ''}`}>
            <NumberInput value={el.size?.xdim ?? 0.33} min={0.05} step={0.01}
              onCommit={(v) => bc('size.xdim', (b) => void (b.size = { ...b.size, xdim: v }))} />
          </Field>
        )}
        {desc?.supportsCircular && (
          <>
            <Field label={t('bc.layout')}>
              <Select value={layout.kind} options={[{ value: 'linear', label: t('bc.linear') }, { value: 'circular', label: t('bc.circular') }]}
                onChange={(v) => bc('layout', (b) => {
                  if (v === 'linear') return void (b.layout = undefined);
                  const side = Math.max(Math.min(b.width, b.height), 30);
                  b.width = side;
                  b.height = side;
                  b.layout = { kind: 'circular', innerRadius: Math.round(side * 0.3), outerRadius: Math.round(side * 0.48), startAngle: 0 };
                })} />
            </Field>
            {layout.kind === 'circular' && (
              <div className="grid2">
                <Field label={t('bc.innerRadius')}><NumberInput value={layout.innerRadius} min={1} step={0.5}
                  onCommit={(v) => bc('layout.in', (b) => void (b.layout?.kind === 'circular' && (b.layout.innerRadius = v)))} /></Field>
                <Field label={t('bc.outerRadius')}><NumberInput value={layout.outerRadius} min={1} step={0.5}
                  onCommit={(v) => bc('layout.out', (b) => void (b.layout?.kind === 'circular' && (b.layout.outerRadius = v)))} /></Field>
                <Field label={t('bc.startAngle')}><NumberInput value={layout.startAngle ?? 0} step={5}
                  onCommit={(v) => bc('layout.ang', (b) => void (b.layout?.kind === 'circular' && (b.layout.startAngle = v)))} /></Field>
              </div>
            )}
          </>
        )}
      </Section>

      {desc?.inputSchema?.properties && <OptionsForm el={el} desc={desc} bc={bc} />}

      <Section title={t('bc.colors')}>
        <div className="grid2">
          <Field label={t('bc.bars')}><ColorInput value={el.foreground ?? '#000000'} onCommit={(v) => bc('fg', (b) => void (b.foreground = v ?? '#000000'))} /></Field>
          <Field label={t('bc.background')}><ColorInput value={el.background} allowEmpty onCommit={(v) => bc('bg', (b) => void (b.background = v))} /></Field>
        </div>
      </Section>
    </>
  );
}

/** Formulário gerado do `inputSchema` (boolean, enum, number/integer, string). */
function OptionsForm({ el, desc, bc }: { el: BarcodeEl; desc: SymbologyDescriptor; bc: (f: string, r: (b: Draft<BarcodeEl>) => void) => void }) {
  const props = Object.entries(desc.inputSchema?.properties ?? {}).filter(([k]) => !MANAGED.has(k));
  if (!props.length) return null;
  const valueOf = (k: string, s: JsonSchema) => el.options?.[k] ?? desc.defaults?.[k] ?? s.default;
  const set = (k: string, v: unknown) => bc(`opt.${k}`, (b) => void (b.options = { ...b.options, [k]: v }));
  const reset = (k: string) =>
    bc(`opt.${k}`, (b) => {
      if (!b.options) return;
      const { [k]: _, ...rest } = b.options;
      b.options = Object.keys(rest).length ? rest : undefined;
    });

  return (
    <Section title={t('bc.optionsOf', { label: desc.label })}>
      {props.map(([k, s]) => {
        const v = valueOf(k, s);
        const label = s.title ?? k;
        const custom = el.options && k in el.options;
        const resetBtn = custom ? (
          <button className="icon-btn" title={t('bc.resetDefault')} aria-label={t('bc.resetDefaultOf', { label })} onClick={() => reset(k)}>↺</button>
        ) : null;
        if (s.type === 'boolean') {
          return (
            <div key={k} className="row">
              <Toggle label={label} checked={v === true} onChange={(x) => set(k, x)} />
              {resetBtn}
            </div>
          );
        }
        if (s.enum) {
          const opts = [{ value: '', label: t('bc.default') }, ...s.enum.map((e) => ({ value: String(e), label: String(e) }))];
          return (
            <Field key={k} label={label}>
              <span className="row">
                <Select value={v === undefined ? '' : String(v)} options={opts}
                  onChange={(x) => (x === '' ? reset(k) : set(k, s.type === 'integer' || s.type === 'number' ? Number(x) : x))} />
                {resetBtn}
              </span>
            </Field>
          );
        }
        if (s.type === 'integer' || s.type === 'number') {
          const hint = [
            v === undefined && t('bc.auto'),
            s.minimum !== undefined && t('bc.min', { v: s.minimum }),
            s.maximum !== undefined && t('bc.max', { v: s.maximum }),
          ].filter(Boolean).join(' · ');
          return (
            <Field key={k} label={label} hint={hint || undefined}>
              <span className="row">
                <NumberInput value={typeof v === 'number' ? v : s.minimum ?? 0} min={s.minimum} max={s.maximum} step={s.type === 'integer' ? 1 : 0.1}
                  onCommit={(x) => set(k, s.type === 'integer' ? Math.round(x) : x)} />
                {resetBtn}
              </span>
            </Field>
          );
        }
        return (
          <Field key={k} label={label}>
            <span className="row">
              <TextInput value={typeof v === 'string' ? v : ''} onCommit={(x) => (x ? set(k, x) : reset(k))} />
              {resetBtn}
            </span>
          </Field>
        );
      })}
      <p className="muted small">{t('bc.schemaNote')}</p>
    </Section>
  );
}

/** Edição em lote de barcodes (RF-BC-EL-05): valores divergentes aparecem como “—”. */
export function BarcodeMultiSection({ els }: { els: ReportElement[] }) {
  const bcs = els.filter((e): e is BarcodeEl => e.type === 'barcode');
  if (!bcs.length) return null;
  const isBc = (e: ReportElement) => e.type === 'barcode';
  const val = <T,>(get: (e: BarcodeEl) => T) => {
    const v = common(bcs, get as (e: ReportElement) => T);
    return { value: v === MIXED || v === undefined ? undefined : v, mixed: v === MIXED };
  };
  const rot = val((e) => String(e.rotation ?? 0));
  const show = val((e) => e.hrt?.show !== false);
  const xdim = val((e) => e.size?.xdim ?? 0.33);
  const fg = val((e) => e.foreground ?? '#000000');
  const editBc = (field: string, recipe: (b: Draft<BarcodeEl>) => void) =>
    editSelection(`bc.${field}`, (e) => void (e.type === 'barcode' && recipe(e)), isBc);
  return (
    <Section title={bcs.length === els.length ? t('bc.multiTitle') : t('bc.multiTitleOf', { n: bcs.length, total: els.length })}>
      <div className="grid2">
        <Field label={t('bc.rotation')}>
          <Select value={rot.mixed ? undefined : rot.value} options={ROTATIONS}
            onChange={(v) => editBc('rotation', (b) => void (b.rotation = (Number(v) || undefined) as BarcodeSpec['rotation']))} />
        </Field>
        <Field label={t('bc.xdim')}>
          <NumberInput value={xdim.value ?? 0.33} mixed={xdim.mixed} min={0.05} step={0.01}
            onCommit={(v) => editBc('xdim', (b) => void (b.size = { ...b.size, xdim: v }))} />
        </Field>
      </div>
      <Toggle label={t('bc.showHrt')} checked={!!show.value} mixed={show.mixed}
        onChange={(v) => editBc('hrt', (b) => void (b.hrt = { ...b.hrt, show: v }))} />
      <Field label={t('bc.barColor')}>
        <ColorInput value={fg.value} mixed={fg.mixed} onCommit={(v) => editBc('fg', (b) => void (b.foreground = v ?? '#000000'))} />
      </Field>
    </Section>
  );
}
