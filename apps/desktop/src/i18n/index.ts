// Internacionalização da interface (pt-BR, en-US, es-ES). Sem dependência externa: dicionários
// tipados (en-US/es-ES precisam ter todas as chaves do pt-BR) e um store com o idioma atual.
// O idioma do *relatório* (números, datas) é outra coisa e não depende deste módulo.
import { create } from 'zustand';
import { enUS } from './en-US';
import { esES } from './es-ES';
import { ptBR, type MessageKey, type Messages } from './pt-BR';

export type Locale = 'pt-BR' | 'en-US' | 'es-ES';
export type { MessageKey };

export const LOCALES: { value: Locale; label: string }[] = [
  { value: 'pt-BR', label: 'Português (Brasil)' },
  { value: 'en-US', label: 'English (US)' },
  { value: 'es-ES', label: 'Español (España)' },
];

const DICTS: Record<Locale, Messages> = { 'pt-BR': ptBR, 'en-US': enUS, 'es-ES': esES };
const KEY = 'novareport.locale';

/** Idioma salvo ou, na primeira vez, o mais próximo dos idiomas do sistema (padrão pt-BR). */
export function detectLocale(stored?: string | null, languages: readonly string[] = navigator.languages ?? []): Locale {
  if (stored && stored in DICTS) return stored as Locale;
  for (const l of languages) {
    const lang = l.toLowerCase();
    if (lang.startsWith('pt')) return 'pt-BR';
    if (lang.startsWith('en')) return 'en-US';
    if (lang.startsWith('es')) return 'es-ES';
  }
  return 'pt-BR';
}

function stored() {
  try {
    return localStorage.getItem(KEY);
  } catch {
    return null;
  }
}

interface I18nState {
  locale: Locale;
  setLocale: (l: Locale) => void;
}

export const useI18n = create<I18nState>((set) => ({
  locale: detectLocale(stored()),
  setLocale: (locale) => {
    try {
      localStorage.setItem(KEY, locale);
    } catch {
      /* preferência apenas local */
    }
    document.documentElement.lang = locale;
    set({ locale });
  },
}));

/** Traduz uma chave no idioma atual, com `{param}` substituídos. */
export function translate(locale: Locale, key: MessageKey, params?: Record<string, string | number>): string {
  const text = DICTS[locale][key] ?? ptBR[key] ?? key;
  return params ? text.replace(/\{(\w+)\}/g, (m, p: string) => (p in params ? String(params[p]) : m)) : text;
}

/** Tradução fora de componentes (comandos, notificações). */
export const t = (key: MessageKey, params?: Record<string, string | number>) => translate(useI18n.getState().locale, key, params);

/** Hook: re-renderiza quando o idioma muda. */
export function useT() {
  const locale = useI18n((s) => s.locale);
  return (key: MessageKey, params?: Record<string, string | number>) => translate(locale, key, params);
}

/** Aplica o idioma inicial ao documento (atributo `lang`, usado por leitores de tela e hifenização). */
export function applyInitialLocale() {
  document.documentElement.lang = useI18n.getState().locale;
}

/** Traduz uma mensagem do backend que tenha `code` (ex.: `issue.<code>`); sem tradução, usa `fallback`. */
export function translateCode(prefix: string, code: string | undefined, params: Record<string, string> | undefined, fallback: string): string {
  if (!code) return fallback;
  const key = `${prefix}.${code}` as MessageKey;
  if (!(key in ptBR)) return fallback;
  // nomes de banda nos parâmetros (`reportHeader`) também são traduzidos
  const p = { ...params };
  if (p.band && (`band.${p.band}` as MessageKey) in ptBR) p.band = t(`band.${p.band}` as MessageKey);
  return t(key, p);
}
