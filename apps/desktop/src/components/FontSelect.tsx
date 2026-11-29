// Seletor de fontes agrupado por origem (embutida, projeto, usuário, extensões, sistema),
// a partir do `fontCatalog` do backend (mockup aprovado, fluxo 6; SRS RF-BC-FNT-01).
import type { FontFamilyEntry } from '../domain/types';
import { t, type MessageKey } from '../i18n';
import { useUi } from '../state/uiStore';

const NO_CATALOG: FontFamilyEntry[] = [];

/** Ordem dos grupos e rótulo traduzido de cada origem (`extensão <id>` vira um grupo por extensão). */
export function groupFonts(catalog: FontFamilyEntry[]): { label: string; families: string[] }[] {
  const order = ['embutida', 'projeto', 'usuário', 'extensão', 'sistema'];
  const groups = new Map<string, string[]>();
  for (const f of catalog) groups.set(f.origin, [...(groups.get(f.origin) ?? []), f.family]);
  const rank = (origin: string) => {
    const i = order.findIndex((o) => origin === o || origin.startsWith(`${o} `));
    return i < 0 ? order.length : i;
  };
  const label = (origin: string) => {
    const key = ({ embutida: 'font.builtin', projeto: 'font.project', 'usuário': 'font.user', sistema: 'font.system' } as Record<string, MessageKey>)[origin];
    if (key) return t(key);
    if (origin.startsWith('extensão ')) return t('font.extension', { id: origin.slice('extensão '.length) });
    return origin;
  };
  return [...groups.entries()]
    .sort(([a], [b]) => rank(a) - rank(b) || a.localeCompare(b))
    .map(([origin, families]) => ({ label: label(origin), families: [...families].sort((x, y) => x.localeCompare(y)) }));
}

export function FontSelect({
  value,
  onChange,
  placeholder,
  ariaLabel,
}: {
  value?: string;
  onChange: (family: string | undefined) => void;
  /** Rótulo da opção "padrão" (valor vazio). Sem ele, não há opção vazia. */
  placeholder?: string;
  ariaLabel?: string;
}) {
  const catalog = useUi((s) => s.info?.fontCatalog) ?? NO_CATALOG;
  const fallback = useUi((s) => s.info?.fonts);
  const groups = catalog.length ? groupFonts(catalog) : [{ label: t('font.available'), families: fallback ?? [] }];
  const known = groups.some((g) => g.families.includes(value ?? ''));
  return (
    <select aria-label={ariaLabel} value={value ?? ''} onChange={(e) => onChange(e.target.value || undefined)}>
      {placeholder !== undefined && <option value="">{placeholder}</option>}
      {value && !known && <option value={value}>{t('font.missing', { family: value })}</option>}
      {groups.map((g) => (
        <optgroup key={g.label} label={g.label}>
          {g.families.map((f) => (
            <option key={f} value={f} style={{ fontFamily: f }}>{f}</option>
          ))}
        </optgroup>
      ))}
    </select>
  );
}
