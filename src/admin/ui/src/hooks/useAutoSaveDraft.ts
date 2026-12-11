import { useEffect, useEffectEvent, useCallback, useState } from 'react';
import type { components } from '../api/schema';

export interface DraftData {
  title: string;
  content: string;
  contentHtml: string;
  contentDocument?: components['schemas']['ArticleDocument'];
  excerpt: string;
  coverMediaId?: string;
  customHtmlSource?: string;
  contentType?: 'post' | 'page';
  pageEditMode?: 'editor' | 'custom_html';
  categoryId: string;
  tagIds: string[];
  savedAt: number;
}

const DRAFT_PREFIX = 'colophon-autosave-post-';

/** 草稿最大有效时长（ms）：超过 7 天自动失效（sessionStorage 本身标签关闭即清，此值作为额外保险） */
const MAX_DRAFT_AGE_MS = 7 * 24 * 60 * 60 * 1000;

export function useAutoSaveDraft(
  postId: string | undefined,
  formData: Omit<DraftData, 'savedAt'>,
  enabled: boolean
) {
  const key = postId ? `${DRAFT_PREFIX}${postId}` : `${DRAFT_PREFIX}new`;
  const [lastSavedAt, setLastSavedAt] = useState<number | null>(null);
  const content = JSON.stringify(formData);
  const [lastAttempt, setLastAttempt] = useState<{ key: string; content: string; saved: boolean } | null>(null);
  const isSaving = enabled && (key !== lastAttempt?.key || content !== lastAttempt.content);

  const save = useEffectEvent(() => {
    if (lastAttempt?.saved && key === lastAttempt.key && content === lastAttempt.content) return;
    const savedAt = Date.now();
    try {
      sessionStorage.setItem(key, JSON.stringify({ ...formData, savedAt }));
      setLastSavedAt(savedAt);
      setLastAttempt({ key, content, saved: true });
    } catch {
      setLastAttempt({ key, content, saved: false });
    }
  });

  useEffect(() => {
    if (!enabled) return;
    const timer = setTimeout(() => save(), 2000);
    return () => clearTimeout(timer);
  }, [content, key, enabled]);

  const restore = useCallback((): DraftData | null => {
    try {
      const raw = sessionStorage.getItem(key);
      if (!raw) return null;
      const draft: DraftData = JSON.parse(raw);
      // 超过最大有效时长的草稿自动失效
      if (Date.now() - draft.savedAt > MAX_DRAFT_AGE_MS) {
        // 迭代清理所有过期草稿（倒序遍历，防止并发修改导致索引错位）
        for (let i = sessionStorage.length - 1; i >= 0; i--) {
          const k = sessionStorage.key(i);
          if (k && k.startsWith(DRAFT_PREFIX)) {
            const rawDraft = sessionStorage.getItem(k);
            if (rawDraft) {
              try {
                const d: DraftData = JSON.parse(rawDraft);
                if (Date.now() - d.savedAt > MAX_DRAFT_AGE_MS) {
                  sessionStorage.removeItem(k);
                }
              } catch { /* 格式损坏的条目跳过 */ }
            }
          }
        }
        return null;
      }
      return draft;
    } catch {
      return null;
    }
  }, [key]);

  const clear = useCallback(() => {
    sessionStorage.removeItem(key);
  }, [key]);

  return { restore, clear, lastSavedAt, isSaving };
}

/** 退出登录时清理所有草稿（WordPress 做法） */
export function clearAllDrafts(): void {
  try {
    for (let i = sessionStorage.length - 1; i >= 0; i--) {
      const key = sessionStorage.key(i);
      if (key && key.startsWith(DRAFT_PREFIX)) {
        sessionStorage.removeItem(key);
      }
    }
  } catch { /* 静默失败 */ }
}
