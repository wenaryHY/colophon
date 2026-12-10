import { createContext, useContext } from 'react';
import type { I18nContextValue } from './types';

// 创建 Context
export const I18nContext = createContext<I18nContextValue | null>(null);

/**
 * 使用 i18n 的 Hook
 */
export function useI18n(): I18nContextValue {
  const context = useContext(I18nContext);
  if (!context) {
    throw new Error('useI18n must be used within I18nProvider');
  }
  return context;
}

// 导出类型和工具
export type { Language, TFunction } from './types';
export { dictionary } from './dict';
export { detectLanguage, saveLanguage } from './detector';
