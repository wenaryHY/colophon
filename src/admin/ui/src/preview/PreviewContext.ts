import { createContext, useContext } from 'react';

/**
 * 实时预览上下文
 * 管理预览状态（设备、缩放），支持场景注册
 * 内容渲染改为后端 API 驱动，由 PreviewRenderer 负责 fetch
 */

// ==================== 类型定义 ====================

/** 设备类型 */
export type DeviceType = 'desktop' | 'tablet' | 'mobile';

/** 预览状态 */
export interface PreviewState {
  /** 设备模式 */
  device: DeviceType;
  /** 缩放比例 */
  zoom: number;
  /** 当前注册的场景 ID */
  sceneId: string | null;
  /** 刷新计数，用于触发 PreviewRenderer 重新 fetch */
  refreshKey: number;
}

/** 场景配置 - 场景需实现的接口 */
export interface SceneConfig {
  /** 获取预览请求参数（传给后端 API） */
  getRequestParams: () => {
    content: string;
    content_type: string;
  };
  /** 获取主题渲染参数（可选） */
  getThemeParams?: () => {
    theme_slug: string;
    theme_config?: string;
  };
  /** 内容变化回调（可选，用于实时更新）。
   *  回调应返回取消订阅函数（可选） */
  onChange?: (callback: () => void) => (() => void) | void;
}

/** 预览上下文值（包含状态与操作方法） */
export interface PreviewContextType extends PreviewState {
  /** 设置设备模式 */
  setDevice: (device: DeviceType) => void;
  /** 设置缩放比例 */
  setZoom: (zoom: number) => void;

  /** 注册预览场景 */
  registerScene: (id: string, config: SceneConfig) => void;
  /** 注销当前场景 */
  unregisterScene: () => void;

  /** 获取当前请求参数（用于后端 API 调用） */
  getRequestParams: () => { content: string; content_type: string } | null;
  /** 获取当前主题参数 */
  getThemeParams: () => { theme_slug: string; theme_config?: string } | null;

  /** 刷新预览 */
  refresh: () => void;
  /** 在新标签页中打开预览 */
  openInNewTab: (mode?: 'content' | 'theme') => void;
}

/** sessionStorage 键：预览参数传递给新标签页 */
export const SESSION_STORAGE_KEY_FOR_PREVIEW_PARAMETERS_PASSED_TO_NEW_TAB = 'colophon-preview-params';

// ==================== Context ====================

export const PreviewContext = createContext<PreviewContextType | null>(null);

// ==================== Hook ====================

/**
 * 获取预览上下文
 * 必须在 PreviewProvider 内部使用
 */
export function usePreview(): PreviewContextType {
  const ctx = useContext(PreviewContext);
  if (!ctx) {
    throw new Error('usePreview must be used within PreviewProvider');
  }
  return ctx;
}
