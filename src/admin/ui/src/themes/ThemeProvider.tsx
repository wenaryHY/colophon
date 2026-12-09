import {
  createContext, useContext, useState, useCallback, useMemo, useEffect,
  type ReactNode, type CSSProperties,
} from 'react';

export type ThemeMode = 'light' | 'dark';

interface ThemeContextValue {
  /** 当前实际生效的主题（已解析系统偏好） */
  theme: ThemeMode;
  /** 手动切换主题（持久化到 localStorage，此后不再跟随系统） */
  toggleTheme: () => void;
  /** 显式设置主题 */
  setTheme: (mode: ThemeMode) => void;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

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
  const [theme, setThemeState] = useState<ThemeMode>(() => applyAndGet());

  // 自定义 Hook 内联初始化 + 副作用
  function applyAndGet(): ThemeMode {
    const resolved = resolveTheme(readStoredTheme());
    if (typeof document !== 'undefined') applyThemeClass(resolved);
    return resolved;
  }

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

export function useTheme(): ThemeContextValue {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error('useTheme must be used within ThemeProvider');
  return ctx;
}

/** 供主题切换按钮等复用的样式工具 */
export const themeToggleStyle = (): CSSProperties => ({
  width: '32px',
  height: '32px',
  borderRadius: 'var(--radius-md)',
  border: 'none',
  background: 'transparent',
  color: 'var(--md-on-surface-variant)',
  display: 'inline-flex',
  alignItems: 'center',
  justifyContent: 'center',
  cursor: 'pointer',
  transition: 'background var(--transition-fast), color var(--transition-fast)',
});