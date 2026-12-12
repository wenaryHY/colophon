import { useEffect, useState } from 'react';

/** 后端预览请求参数 */
interface PreviewRequestParams {
  content: string;
  content_type: string;
}

/** 主题预览请求参数 */
interface ThemePreviewParams {
  theme_slug: string;
  theme_config?: string;
}

// ==================== 常量 ====================

/** 防抖延迟（ms） */
const DEBOUNCE_DELAY = 300;

// ==================== Hook: 防抖 fetch 预览 ====================

/**
 * 向后端 API 发起预览请求，返回渲染后的 HTML
 * 内置 300ms 防抖，避免频繁请求
 * 根据 mode 切换请求端点：content → /api/v1/preview/content，theme → /api/v1/preview/theme
 * @param mode - 预览模式（内容渲染 / 主题渲染）
 * @param params - 内容预览请求参数
 * @param themeParams - 主题预览请求参数
 * @param refreshKey - 刷新计数，变化时强制重新 fetch
 */
export function usePreviewFetch(
  mode: 'content' | 'theme',
  params: PreviewRequestParams | null,
  themeParams: ThemePreviewParams | null,
  refreshKey: number,
) {
  const [html, setHtml] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const { content, content_type } = params ?? {};
  const { theme_slug, theme_config } = themeParams ?? {};

  useEffect(() => {
    // 根据 mode 判断是否有有效参数
    const hasValidParams =
      mode === 'content'
        ? !!content
        : !!theme_slug;

    if (!hasValidParams) {
      setHtml('');
      setLoading(false);
      setError(null);
      return;
    }

    let cancelled = false;
    const controller = new AbortController();

    const timer = setTimeout(async () => {
      if (cancelled) return;

      setLoading(true);
      setError(null);
      try {
        const formData = new URLSearchParams();
        let endpoint: string;

        if (mode === 'content' && content !== undefined && content_type !== undefined) {
          formData.append('content', content);
          formData.append('content_type', content_type);
          endpoint = '/api/v1/preview/content';
        } else if (mode === 'theme' && theme_slug !== undefined) {
          // 始终发送 content（后端 preview_theme handler 要求 content 必填）
          if (content !== undefined && content_type !== undefined) {
            formData.append('content', content);
            formData.append('content_type', content_type);
          }
          formData.append('theme_slug', theme_slug);
          if (theme_config) {
            formData.append('theme_config', theme_config);
          }
          endpoint = '/api/v1/preview/theme';
        } else {
          return;
        }

        const resp = await fetch(endpoint, {
          method: 'POST',
          body: formData,
          credentials: 'include',
          signal: controller.signal,
        });
        if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
        const text = await resp.text();
        if (!cancelled) {
          setHtml(text);
        }
      } catch (e) {
        if (!cancelled) {
          setError(e instanceof Error ? e.message : 'Unknown error');
        }
      } finally {
        if (!cancelled) {
          setLoading(false);
        }
      }
    }, DEBOUNCE_DELAY);

    return () => {
      cancelled = true;
      controller.abort();
      clearTimeout(timer);
    };
  }, [
    mode,
    content,
    content_type,
    theme_slug,
    theme_config,
    refreshKey,
  ]);

  return { html, loading, error };
}
