import {
  useState, useCallback, useMemo, useEffect,
  type ReactNode,
} from 'react';

import { ThemeContext, type ThemeMode } from './ThemeContext';

const STORAGE_KEY = 'colophon-admin-theme';

/** 读取用户选择；未选择时返回 null（表示跟随系统） */
function readStoredTheme(): ThemeMode | null {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw === 'light' || raw === 'dark') return raw;
  } catch {
    /* ignore */
  }
  return null;
}

/** 解析当前应生效的主题 */
function resolveTheme(mode: ThemeMode | null): ThemeMode {
  if (mode) return mode;
  if (typeof window !== 'undefined' && window.matchMedia) {
    return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  }
  return 'light';
}

function applyThemeClass(theme: ThemeMode) {
  const root = document.documentElement;
  root.classList.toggle('dark', theme === 'dark');
  root.setAttribute('data-theme', theme);
  root.style.colorScheme = theme;
}

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [theme, setThemeState] = useState<ThemeMode>(() => {
    const resolved = resolveTheme(readStoredTheme());
    if (typeof document !== 'undefined') applyThemeClass(resolved);
    return resolved;
  });

  const setTheme = useCallback((mode: ThemeMode) => {
    try {
      localStorage.setItem(STORAGE_KEY, mode);
    } catch {
      /* ignore */
    }
    setThemeState(mode);
    if (typeof document !== 'undefined') applyThemeClass(mode);
  }, []);

  const toggleTheme = useCallback(() => {
    setThemeState((prev) => {
      const next: ThemeMode = prev === 'dark' ? 'light' : 'dark';
      try {
        localStorage.setItem(STORAGE_KEY, next);
      } catch {
        /* ignore */
      }
      if (typeof document !== 'undefined') applyThemeClass(next);
      return next;
    });
  }, []);

  // 监听系统主题变化：仅当用户未手动选择时跟随
  useEffect(() => {
    if (typeof window === 'undefined' || !window.matchMedia) return;
    const mql = window.matchMedia('(prefers-color-scheme: dark)');
    const onChange = (e: MediaQueryListEvent) => {
      if (!readStoredTheme()) {
        const next: ThemeMode = e.matches ? 'dark' : 'light';
        setThemeState(next);
        applyThemeClass(next);
      }
    };
    mql.addEventListener?.('change', onChange);
    return () => mql.removeEventListener?.('change', onChange);
  }, []);

  const value = useMemo(
    () => ({ theme, toggleTheme, setTheme }),
    [theme, toggleTheme, setTheme]
  );

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}
