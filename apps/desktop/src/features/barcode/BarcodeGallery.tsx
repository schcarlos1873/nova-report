// Galeria de códigos de barras do Ribbon (mockup aprovado, fluxo 1): categorias, busca por
// nome/sinônimo/norma, clique para inserir ou arrastar para uma banda.
import { useEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import type { SymbologyCategory, SymbologyDescriptor } from '../../domain/types';
import { CATEGORY_ORDER, matchesSymbology, useExtensions, useSymbologies } from '../../state/barcodes';
import { t } from '../../i18n';
import { insertBarcode } from '../../state/commands';
import { useUi } from '../../state/uiStore';
import { beginDrag, endDrag } from '../designer/dnd';

export function BarcodeGallery({ anchor, onClose }: { anchor: HTMLElement; onClose: () => void }) {
  const symbologies = useSymbologies();
  const snapshot = useExtensions((s) => s.snapshot);
  const [query, setQuery] = useState('');
  const [category, setCategory] = useState<SymbologyCategory | 'all'>('all');
  const ref = useRef<HTMLDivElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const r = anchor.getBoundingClientRect();
  const left = Math.max(8, Math.min(r.left - 220, window.innerWidth - 580));

  useEffect(() => {
    searchRef.current?.focus();
    const down = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node) && !anchor.contains(e.target as Node)) onClose();
    };
    document.addEventListener('mousedown', down);
    return () => document.removeEventListener('mousedown', down);
  }, [anchor, onClose]);

  const groups = useMemo(() => {
    const list = symbologies.filter((s) => (category === 'all' || s.category === category) && matchesSymbology(s, query));
    return CATEGORY_ORDER.map((c) => ({ c, items: list.filter((s) => s.category === c) })).filter((g) => g.items.length);
  }, [symbologies, category, query]);
  const hit = (s: SymbologyDescriptor) => {
    const q = query.trim().toLowerCase();
    const alias = q && (s.aliases ?? []).find((a) => a.toLowerCase().includes(q));
    return alias ? t('gal.alias', { alias }) : s.standard ?? s.extension;
  };
  const disabled = (snapshot?.extensions ?? []).filter((e) => e.state !== 'active' && e.symbologies.length);
  const insert = (s: SymbologyDescriptor) => {
    insertBarcode(s);
    onClose();
  };

  return createPortal(
    <div
      ref={ref}
      className="bc-gallery"
      role="dialog"
      aria-label={t('gal.label')}
      style={{ top: r.bottom + 4, left }}
      onKeyDown={(e) => e.key === 'Escape' && (onClose(), anchor.focus())}
    >
      <div className="row">
        <input
          ref={searchRef}
          type="search"
          value={query}
          placeholder={t('gal.search')}
          aria-label={t('gal.searchLabel')}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            const first = groups[0]?.items[0];
            if (e.key === 'Enter' && first) insert(first);
          }}
        />
        <button className="icon-btn" aria-label={t('gal.close')} onClick={onClose}>×</button>
      </div>
      <div className="bc-cats" role="group" aria-label={t('gal.categories')}>
        {(['all', ...CATEGORY_ORDER] as const).map((c) => (
          <button key={c} className={`chip${category === c ? ' on' : ''}`} aria-pressed={category === c} onClick={() => setCategory(c)}>
            {c === 'all' ? t('gal.all') : t(`cat.${c}`)}
          </button>
        ))}
      </div>
      <div className="bc-list">
        {groups.length === 0 && (
          <p className="muted small">
            {query ? t('gal.noneFor', { q: query }) : t('gal.noneInCat')}
            {disabled.length > 0 && t('gal.disabledExt', { list: disabled.map((d) => d.displayName).join(', ') })}
          </p>
        )}
        {groups.map(({ c, items }) => (
          <div key={c} className="bc-group">
            <div className="bc-sec">{t(`cat.${c}`)}</div>
            <div className="bc-items">
              {items.map((s) => (
                <button
                  key={`${s.extension}/${s.id}`}
                  className="bc-item"
                  draggable
                  title={t('gal.itemTip', { label: s.label, standard: s.standard ?? '', extension: s.extension })}
                  onClick={() => insert(s)}
                  onDragStart={(e) => {
                    beginDrag(e, { barcode: s, label: s.label });
                    setTimeout(onClose, 0);
                  }}
                  onDragEnd={endDrag}
                >
                  <b>
                    {s.label} {s.experimental && <span className="tag exp">{t('bc.experimental')}</span>}
                  </b>
                  <small>{hit(s)}</small>
                </button>
              ))}
            </div>
          </div>
        ))}
      </div>
      <p className="muted small" style={{ margin: '6px 2px 0' }}>
        {t('gal.footer')}{' '}
        <button className="link" onClick={() => (onClose(), useUi.getState().set({ showExtensions: true }))}>{t('gal.manage')}</button>
      </p>
    </div>,
    document.body,
  );
}
