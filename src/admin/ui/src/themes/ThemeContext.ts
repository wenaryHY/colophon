import { createContext, useContext, type CSSProperties } from 'react';

export type ThemeMode = 'light' | 'dark';

interface ThemeContextValue {
  /** 当前实际生效的主题（已解析系统偏好） */
  theme: ThemeMode;
  /** 手动切换主题（持久化到 localStorage，此后不再跟随系统） */
  toggleTheme: () => void;
  /** 显式设置主题 */
  setTheme: (mode: ThemeMode) => void;
}

export const ThemeContext = createContext<ThemeContextValue | null>(null);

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
