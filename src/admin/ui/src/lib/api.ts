import { QueryClient } from '@tanstack/react-query';
import {
  API_PREFIX,
  ApiClientError,
  apiClient,
  clearAccessToken,
  getAccessToken,
  notifyAuthExpired,
  setAccessToken,
  setOnAuthExpired,
  tryRefreshToken,
  unwrapApiData,
} from '../api/client';
import type { PaginatedResponse } from '../types';

export const API = `${window.location.protocol}//${window.location.host}`;

export {
  API_PREFIX,
  ApiClientError,
  apiClient,
  clearAccessToken,
  getAccessToken,
  setAccessToken,
  setOnAuthExpired,
};

// ── 核心请求函数 ──

function buildUrl(path: string): string {
  if (path.startsWith('http')) return path;
  if (path.startsWith(API_PREFIX)) return path;
  return `${API_PREFIX}${path.startsWith('/') ? '' : '/'}${path}`;
}

function buildHeaders(opts: RequestInit): Headers {
  const headers = new Headers(opts.headers as HeadersInit | undefined);

  // Content-Type 自动推断：有 body 且未显式设置时默认 JSON（FormData 除外——浏览器自动设 multipart）
  if (opts.body && !(opts.body instanceof FormData) && !headers.has('Content-Type')) {
    headers.set('Content-Type', 'application/json');
  }

  // 如果有内存中的 accessToken，用 Bearer header（快路径）
  const token = getAccessToken();
  if (token) {
    headers.set('Authorization', `Bearer ${token}`);
  }
  // 否则不设 Authorization——靠 cookie 兜底（方案 C）
  // credentials: 'include' 已在 fetch 中设置

  return headers;
}

export async function api<T = unknown>(path: string, opts: RequestInit = {}, isRetry = false): Promise<T> {
  const url = buildUrl(path);

  const response = await fetch(url, {
    ...opts,
    credentials: 'include',
    headers: buildHeaders(opts),
  });

  // 401 自动刷新（isRetry 防止无限重试）
  if (response.status === 401 && !isRetry) {
    // 1. 尝试 refresh
    const refreshed = await tryRefreshToken();
    if (refreshed) {
      // 2. refresh 成功 → 重试原请求（带新 token）
      return api(path, opts, true);
    }
    // 3. refresh 失败 → 触发过期回调
    notifyAuthExpired();
    throw new ApiClientError(401, 'Unauthorized');
  }

  if (!response.ok) {
    let errorMessage = `Request failed: ${response.status}`;
    try {
      const errorBody = await response.json() as { message?: string };
      if (errorBody.message) {
        errorMessage = errorBody.message;
      }
    } catch {
      // 响应体非 JSON 或解析失败，使用默认消息
    }
    throw new ApiClientError(response.status, errorMessage);
  }

  return response.json() as T;
}

interface ApiResponse<T = unknown> {
  code: number;
  message: string;
  data?: T;
  request_id: string;
}

export async function apiData<T = unknown>(path: string, opts: RequestInit = {}): Promise<T> {
  const response = await api<ApiResponse<T>>(path, opts);
  return response.data as T;
}

export function paginationPages<T>(payload: PaginatedResponse<T>): number {
  return Math.max(1, Math.ceil(payload.pagination.total / payload.pagination.page_size));
}

// ── TanStack Query 全局引用 ──

let _queryClient: QueryClient | null = null;

export function setQueryClient(client: QueryClient) {
  _queryClient = client;
}

export function getQueryClient(): QueryClient {
  if (!_queryClient) throw new Error('QueryClient not initialized');
  return _queryClient;
}

// ── Post Revisions API ──

export async function listRevisions(postId: string) {
  const result = await apiClient.GET('/api/v1/admin/posts/{id}/revisions', {
    params: { path: { id: postId } },
  });
  return unwrapApiData(result);
}

export async function getRevision(postId: string, revisionId: string) {
  const result = await apiClient.GET('/api/v1/admin/posts/{id}/revisions/{rev_id}', {
    params: { path: { id: postId, rev_id: revisionId } },
  });
  return unwrapApiData(result);
}

export async function restoreRevision(postId: string, revisionId: string) {
  const result = await apiClient.POST('/api/v1/admin/posts/{id}/revisions/{rev_id}/restore', {
    params: { path: { id: postId, rev_id: revisionId } },
  });
  return unwrapApiData(result) as Promise<import('../types').AdminPost>;
}

// ── MediaCategory API ──

export async function listMediaCategories() {
  const result = await apiClient.GET('/api/v1/admin/media/categories');
  return unwrapApiData(result) as Promise<import('../types').MediaCategory[]>;
}

export async function createMediaCategory(data: import('../types').CreateMediaCategoryRequest) {
  const result = await apiClient.POST('/api/v1/admin/media/categories', {
    body: data,
  });
  return unwrapApiData(result) as Promise<import('../types').MediaCategory>;
}

export async function updateMediaCategory(id: string, data: import('../types').UpdateMediaCategoryRequest) {
  const result = await apiClient.PATCH('/api/v1/admin/media/categories/{id}', {
    params: { path: { id } },
    body: data,
  });
  return unwrapApiData(result) as Promise<import('../types').MediaCategory>;
}

export async function deleteMediaCategory(id: string) {
  const result = await apiClient.DELETE('/api/v1/admin/media/categories/{id}', {
    params: { path: { id } },
  });
  return unwrapApiData(result);
}

// ── Theme API ──

export async function getThemeDetail(slug: string) {
  const result = await apiClient.GET('/api/v1/admin/themes/{slug}/detail', {
    params: { path: { slug } },
  });
  return unwrapApiData(result) as Promise<import('../types').ThemeDetailResponse>;
}

export async function saveThemeConfig(slug: string, config: Record<string, unknown>) {
  const result = await apiClient.PATCH('/api/v1/admin/themes/{slug}/config', {
    params: { path: { slug } },
    body: {
      config: config as Record<string, Record<string, never>>,
    },
  });
  return unwrapApiData(result);
}

export async function activateTheme(slug: string) {
  const result = await apiClient.POST('/api/v1/admin/themes/{slug}/activate', {
    params: { path: { slug } },
  });
  return unwrapApiData(result);
}

export async function deleteTheme(slug: string) {
  const result = await apiClient.DELETE('/api/v1/admin/themes/{slug}', {
    params: { path: { slug } },
  });
  return unwrapApiData(result);
}

export async function uploadTheme(file: File) {
  const formData = new FormData();
  formData.append('file', file);
  return apiData<import('../types').ThemeUploadResponse>(`${API_PREFIX}/admin/themes/upload`, {
    method: 'POST',
    body: formData,
  });
}

// ── Backup API ──

export async function createBackup(provider: string = 'local') {
  const result = await apiClient.POST('/api/v1/admin/backup', {
    body: { provider },
  });
  return unwrapApiData(result);
}

export async function listBackups() {
  const result = await apiClient.GET('/api/v1/admin/backup/list');
  return unwrapApiData(result);
}

export async function restoreBackup(backupId: string) {
  return apiData(`${API_PREFIX}/admin/backup/restore`, {
    method: 'POST',
    body: JSON.stringify({ backup_id: backupId }),
  });
}

export async function getBackupSchedule() {
  const result = await apiClient.GET('/api/v1/admin/backup/schedule');
  return unwrapApiData(result);
}

export async function updateBackupSchedule(data: import('../types').BackupScheduleRequest) {
  const result = await apiClient.PATCH('/api/v1/admin/backup/schedule', {
    body: data,
  });
  return unwrapApiData(result);
}

export async function deleteBackup(id: string) {
  const result = await apiClient.DELETE('/api/v1/admin/backup/{id}', {
    params: { path: { id } },
  });
  return unwrapApiData(result);
}

export async function mergeRestoreBackup(id: string) {
  const result = await apiClient.POST('/api/v1/admin/backups/{id}/merge-restore', {
    params: { path: { id } },
  });
  return unwrapApiData(result);
}

// ── 回收站 API ──

export async function listTrash(type?: string) {
  const result = await apiClient.GET('/api/v1/admin/trash', {
    params: { query: type ? { type } : {} },
  });
  return unwrapApiData(result);
}

export async function restoreTrashItem(itemType: string, id: string) {
  const result = await apiClient.POST('/api/v1/admin/trash/{item_type}/{id}/restore', {
    params: { path: { item_type: itemType, id } },
  });
  return unwrapApiData(result);
}

export async function purgeTrashItem(itemType: string, id: string) {
  const result = await apiClient.DELETE('/api/v1/admin/trash/{item_type}/{id}', {
    params: { path: { item_type: itemType, id } },
  });
  return unwrapApiData(result);
}

export async function purgeExpiredTrash() {
  const result = await apiClient.POST('/api/v1/admin/trash/purge-expired');
  return unwrapApiData(result);
}
