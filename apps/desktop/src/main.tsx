import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import './styles.css';
import { applyInitialTheme } from './state/theme';
import { applyInitialLocale } from './i18n';

applyInitialTheme();
applyInitialLocale();

async function bootstrap() {
  if (import.meta.env.DEV && !('__TAURI_INTERNALS__' in window)) {
    const { installDevMock, demoReport, cascadeReport } = await import('./infra/devMock');
    installDevMock();
    const demo = new URLSearchParams(location.search).get('demo');
    if (demo !== null) {
      const { useReport } = await import('./state/reportStore');
      // ?demo=cascata abre o exemplo de filtros em cascata
      if (demo === 'cascata') useReport.getState().load(cascadeReport, '/demo/vendas_cascata.nrep');
      else useReport.getState().load(demoReport, '/demo/vendas_por_regiao.nrep');
    }
    // ?dialog=parameter|dataSource|dataset|image|group|connections e ?mode=preview facilitam inspeção visual automatizada
    const { useUi } = await import('./state/uiStore');
    const q = new URLSearchParams(location.search);
    const dialog = q.get('dialog');
    if (dialog) useUi.getState().set({ dialog: { kind: dialog, target: q.get('target') ?? undefined } as never });
    if (q.get('mode') === 'preview') useUi.getState().set({ mode: 'preview' });
    // ?lang=en-US|es-ES|pt-BR e ?theme=light|dark|system (inspeção visual)
    const lang = q.get('lang');
    if (lang) (await import('./i18n')).useI18n.getState().setLocale(lang as never);
    const theme = q.get('theme');
    if (theme) (await import('./state/theme')).useTheme.getState().setPref(theme as never);
    // ?tab=insert, ?ext=1 (painel de Extensões) e ?bc=code128|qrcode (insere e seleciona um barcode)
    const tab = q.get('tab');
    if (tab) useUi.getState().set({ ribbonTab: tab as never });
    if (q.get('ext')) useUi.getState().set({ showExtensions: true });
    const bc = q.get('bc');
    if (bc) {
      const [{ useExtensions, activeSymbologies }, cmd] = await Promise.all([import('./state/barcodes'), import('./state/commands')]);
      await useExtensions.getState().load();
      for (const id of bc.split(',')) {
        const sym = activeSymbologies(useExtensions.getState().snapshot).find((s) => s.id === id);
        if (sym) cmd.insertBarcode(sym);
      }
    }
    // ?gallery=1 abre a galeria de barcodes (aba Inserir)
    if (q.get('gallery')) {
      useUi.getState().set({ ribbonTab: 'insert' });
      setTimeout(() => (document.querySelector('[data-action="barcode-gallery"]') as HTMLButtonElement | null)?.click(), 300);
    }
  }
  ReactDOM.createRoot(document.getElementById('root')!).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  );
}

bootstrap();
