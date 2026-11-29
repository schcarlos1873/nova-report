// Tema da interface: Sistema (segue o SO), Claro ou Escuro. Persistido localmente.
// O CSS usa `data-theme` em <html>: ausente = `prefers-color-scheme`; 'light'/'dark' = forçado.
// O papel do relatório (canvas e preview) continua branco nos dois temas.
import { create } from 'zustand';

export type ThemePref = 'system' | 'light' | 'dark';
const KEY = 'novareport.theme';

function stored(): ThemePref {
  try {
    const v = localStorage.getItem(KEY);
    return v === 'light' || v === 'dark' ? v : 'system';
  } catch {
    return 'system';
  }
}

export function applyTheme(pref: ThemePref) {
  const root = document.documentElement;
  if (pref === 'system') delete root.dataset.theme;
  else root.dataset.theme = pref;
}

interface ThemeState {
  pref: ThemePref;
  setPref: (p: ThemePref) => void;
}

export const useTheme = create<ThemeState>((set) => ({
  pref: stored(),
  setPref: (pref) => {
    try {
      localStorage.setItem(KEY, pref);
    } catch {
      /* preferência apenas local */
    }
    applyTheme(pref);
    set({ pref });
  },
}));

/** Chamado antes do primeiro render, para não piscar no tema errado. */
export function applyInitialTheme() {
  applyTheme(useTheme.getState().pref);
}
