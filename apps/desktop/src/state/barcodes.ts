// Catálogo de simbologias vindo das extensões ativas (`list_extensions`) e o preview do
// barcode no canvas (`render_barcode_preview`, mesma engine do PDF). docs/barcode/SRS.md §3.1.
import { useEffect, useState } from 'react';
import { create } from 'zustand';
import { api } from '../infra/api';
import { useUi } from './uiStore';
import type {
  BarcodePreview,
  BarcodeSpec,
  ExtensionsSnapshot,
  InstallReport,
  ReportElement,
  SymbologyCategory,
  SymbologyDescriptor,
} from '../domain/types';

export const CATEGORY_LABELS: Record<SymbologyCategory, string> = {
  linear: 'Linear',
  matrix: '2D Matriz',
  stacked: 'Empilhado',
  composite: 'Composto',
  postal: 'Postal',
};
export const CATEGORY_ORDER: SymbologyCategory[] = ['linear', 'matrix', 'stacked', 'composite', 'postal'];

/** Atalhos do Ribbon (aparecem se a extensão estiver ativa). */
export const QUICK_SYMBOLOGIES = [
  { extension: 'nova.barcode-zint', id: 'code128', icon: '▥', label: 'Code 128' },
  { extension: 'nova.barcode-zint', id: 'code39', icon: '▤', label: 'Code 39' },
  { extension: 'nova.barcode-zint', id: 'qrcode', icon: '▦', label: 'QR Code' },
  { extension: 'nova.barcode-zint', id: 'datamatrix', icon: '▚', label: 'Data Matrix' },
];

interface ExtensionsState {
  snapshot?: ExtensionsSnapshot;
  loading: boolean;
  error?: string;
  load: () => Promise<void>;
  reload: (reportPath?: string) => Promise<void>;
  setEnabled: (id: string, enabled: boolean) => Promise<void>;
  install: (path: string) => Promise<InstallReport>;
}

export const useExtensions = create<ExtensionsState>((set) => ({
  loading: false,
  load: async () => {
    set({ loading: true });
    try {
      const snapshot = await api.listExtensions();
      registerSamples(snapshot);
      set({ snapshot, error: undefined });
    } catch (e) {
      set({ error: (e as Error).message });
    } finally {
      set({ loading: false });
    }
  },
  reload: async (reportPath) => {
    set({ loading: true });
    try {
      const snapshot = await api.reloadExtensions(reportPath);
      registerSamples(snapshot);
      set({ snapshot, error: undefined });
      clearPreviewCache();
      await refreshAppInfo();
    } catch (e) {
      set({ error: (e as Error).message });
    } finally {
      set({ loading: false });
    }
  },
  setEnabled: async (id, enabled) => {
    const snapshot = await api.setExtensionEnabled(id, enabled);
    registerSamples(snapshot);
    set({ snapshot });
    clearPreviewCache();
    await refreshAppInfo();
  },
  install: async (path) => {
    set({ loading: true });
    try {
      const { report, snapshot } = await api.installExtension(path);
      registerSamples(snapshot);
      set({ snapshot, error: undefined });
      if (report.installed) {
        clearPreviewCache();
        await refreshAppInfo();
      }
      return report;
    } finally {
      set({ loading: false });
    }
  },
}));

/** Fontes e famílias mudam com extensões e `fonts/`: o seletor relê o `app_info`. */
async function refreshAppInfo() {
  try {
    useUi.getState().set({ info: await api.appInfo() });
  } catch {
    /* mantém o catálogo anterior */
  }
}

/** Simbologias das extensões ativas. */
export function activeSymbologies(snapshot?: ExtensionsSnapshot): SymbologyDescriptor[] {
  return (snapshot?.extensions ?? []).filter((e) => e.state === 'active').flatMap((e) => e.symbologies);
}

export function useSymbologies() {
  const snapshot = useExtensions((s) => s.snapshot);
  return activeSymbologies(snapshot);
}

export function findSymbology(list: SymbologyDescriptor[], ref?: { extension: string; id: string }) {
  return ref ? list.find((s) => s.extension === ref.extension && s.id === ref.id) : undefined;
}

/** Busca por nome, sinônimo, norma ou id (RF-BC-EL-03). */
export function matchesSymbology(s: SymbologyDescriptor, query: string) {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  return [s.label, s.id, s.standard ?? '', ...(s.aliases ?? [])].some((t) => t.toLowerCase().includes(q));
}

/** Amostras declaradas pelas extensões (`samples` do manifesto), por id de simbologia. */
const declaredSamples = new Map<string, string>();
function registerSamples(snapshot?: ExtensionsSnapshot) {
  declaredSamples.clear();
  for (const s of activeSymbologies(snapshot)) if (s.sample) declaredSamples.set(s.id, s.sample);
}

/** Valor de amostra para o canvas quando o barcode usa expressão (RF-BC-EL-07). */
export function sampleValue(symbologyId: string): string {
  const declared = declaredSamples.get(symbologyId);
  if (declared) return declared;
  switch (symbologyId) {
    case 'qrcode':
      return 'https://example.com/amostra';
    case 'datamatrix':
      return 'NOVA REPORT 123';
    case 'code39':
      return 'CODE39-123';
    case 'ean13':
      return '789123456789';
    case 'ean8':
      return '9638507';
    case 'upca':
      return '01234567890';
    case 'itf':
    case 'itf14':
      return '12345678901231';
    default:
      return '0123456789';
  }
}

/** Elemento novo para a simbologia: 1D com texto legível; 2D quadrado ajustado à caixa. */
export function barcodeDefaults(s: Pick<SymbologyDescriptor, 'extension' | 'id' | 'category' | 'supportsHrt'>): Partial<ReportElement> {
  const linear = s.category === 'linear' || s.category === 'postal';
  const spec: BarcodeSpec = {
    symbology: { extension: s.extension, id: s.id },
    valueKind: 'text',
    value: sampleValue(s.id),
    foreground: '#000000',
    ...(linear ? { hrt: { show: s.supportsHrt !== false } } : { size: { mode: 'fit' }, hrt: { show: false } }),
  };
  return { ...spec, width: linear ? 50 : 20, height: linear ? 15 : 20 } as Partial<ReportElement>;
}

// ---- preview no canvas ----------------------------------------------------------

const cache = new Map<string, BarcodePreview>();
const pending = new Map<string, Promise<BarcodePreview>>();
const listeners = new Set<() => void>();

export function clearPreviewCache() {
  cache.clear();
  listeners.forEach((l) => l());
}

type BarcodeElement = Extract<ReportElement, { type: 'barcode' }>;

/** Chave do que muda o desenho (posição não entra: o SVG é relativo ao elemento). */
function previewKey(el: BarcodeElement) {
  const { x: _x, y: _y, id: _id, style: _s, visible: _v, ...rest } = el;
  return JSON.stringify(rest);
}

export function fetchPreview(el: BarcodeElement): Promise<BarcodePreview> {
  const key = previewKey(el);
  const hit = cache.get(key);
  if (hit) return Promise.resolve(hit);
  let p = pending.get(key);
  if (!p) {
    p = api.renderBarcodePreview(el, sampleValue(el.symbology.id)).then(
      (r) => {
        cache.set(key, r);
        if (cache.size > 300) cache.delete(cache.keys().next().value as string);
        pending.delete(key);
        return r;
      },
      (e: Error) => {
        pending.delete(key);
        throw e;
      },
    );
    pending.set(key, p);
  }
  return p;
}

/** Preview com debounce (edições rápidas não disparam uma compilação por tecla). */
export function useBarcodePreview(el: ReportElement | undefined, delayMs = 220) {
  const [state, setState] = useState<{ preview?: BarcodePreview; error?: string; loading: boolean }>({ loading: false });
  const [tick, setTick] = useState(0);
  const barcode = el?.type === 'barcode' ? el : undefined;
  const key = barcode ? previewKey(barcode) : '';

  useEffect(() => {
    const l = () => setTick((t) => t + 1);
    listeners.add(l);
    return () => void listeners.delete(l);
  }, []);

  useEffect(() => {
    if (!barcode) return setState({ loading: false });
    const hit = cache.get(key);
    if (hit) return setState({ preview: hit, loading: false });
    let alive = true;
    setState((s) => ({ ...s, loading: true }));
    const t = setTimeout(() => {
      fetchPreview(barcode).then(
        (preview) => alive && setState({ preview, loading: false }),
        (e: Error) => alive && setState({ error: e.message, loading: false }),
      );
    }, delayMs);
    return () => {
      alive = false;
      clearTimeout(t);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, tick]);

  return state;
}

/** SVG → imagem para o Konva. */
export function useSvgImage(svg?: string) {
  const [img, setImg] = useState<HTMLImageElement>();
  useEffect(() => {
    if (!svg) return setImg(undefined);
    const i = new window.Image();
    let alive = true;
    i.onload = () => alive && setImg(i);
    i.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
    return () => void (alive = false);
  }, [svg]);
  return img;
}
