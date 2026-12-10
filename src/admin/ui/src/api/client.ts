import createClient, { type Middleware } from 'openapi-fetch';
import type { paths } from './schema';

/** API version prefix — all API calls use v1 */
export const API_PREFIX = '/api/v1';

export class ApiClientError extends Error {
  status: number;

  constructor(status: number, message: string) {
    super(message);
    this.name = 'ApiClientError';
    this.status = status;
  }
}

// ── 内存中的 access_token ──

let accessToken: string | null = null;

export function getAccessToken(): string | null {
  return accessToken;
}

export function setAccessToken(token: string) {
  accessToken = token;
}

export function clearAccessToken() {
  accessToken = null;
}

// ── 401 过期回调 ──

let onAuthExpired: (() => void) | null = null;

export function setOnAuthExpired(fn: (() => void) | null) {
  onAuthExpired = fn;
}

export function notifyAuthExpired() {
  onAuthExpired?.();
}

// ── 401 自动刷新 ──

let refreshPromise: Promise<string | null> | null = null;

const DEFAULT_BASE_URL =
  typeof window !== 'undefined' && window.location?.host
    ? `${window.location.protocol}//${window.location.host}`
    : 'http://localhost';

async function refreshAccessToken(): Promise<string | null> {
  try {
    const response = await fetch(`${DEFAULT_BASE_URL}${API_PREFIX}/auth/refresh`, {
      method: 'POST',
      credentials: 'include',
    });
    if (!response.ok) return null;
    const json = (await response.json()) as { data?: { access_token?: string } };
    return json.data?.access_token ?? null;
  } catch {
    return null;
  }
}

export async function tryRefreshToken(): Promise<boolean> {
  if (!refreshPromise) {
    refreshPromise = refreshAccessToken().finally(() => {
      refreshPromise = null;
    });
  }
  const newToken = await refreshPromise;
  if (newToken) {
    accessToken = newToken;
    return true;
  }
  clearAccessToken();
  return false;
}

// ── openapi-fetch 客户端 + 鉴权 / 401 刷新中间件 ──

const pendingRequestSnapshots = new Map<string, Request>();

const authMiddleware: Middleware = {
  async onRequest({ request, id }) {
    pendingRequestSnapshots.set(id, request.clone());
    if (accessToken) {
      request.headers.set('Authorization', `Bearer ${accessToken}`);
    }
    return request;
  },
  async onResponse({ request, response, id, options }) {
    const snapshot = pendingRequestSnapshots.get(id);
    pendingRequestSnapshots.delete(id);

    if (response.status !== 401 || request.url.endsWith('/auth/refresh')) {
      return response;
    }

    const refreshed = await tryRefreshToken();
    if (!refreshed) {
      notifyAuthExpired();
      return response;
    }

    const retryBase = snapshot ?? request;
    const retryHeaders = new Headers(retryBase.headers);
    if (accessToken) {
      retryHeaders.set('Authorization', `Bearer ${accessToken}`);
    } else {
      retryHeaders.delete('Authorization');
    }

    const retryRequest = new Request(retryBase, { headers: retryHeaders });
    return options.fetch(retryRequest);
  },
  onError({ id }) {
    pendingRequestSnapshots.delete(id);
  },
};

export const apiClient = createClient<paths>({
  baseUrl: DEFAULT_BASE_URL,
  credentials: 'include',
  fetch: (input: Request) => globalThis.fetch(input),
});

apiClient.use(authMiddleware);

/**
 * Unwraps an `openapi-fetch` `ApiResponse<T>` envelope, throwing `ApiClientError`
 * on HTTP or envelope failure.
 */
export async function unwrapApiData<T>(result: {
  data?: { code: number; message: string; data?: T | null };
  error?: unknown;
  response: Response;
}): Promise<T> {
  if (!result.response.ok || !result.data) {
    const errObj = result.error as { message?: string } | undefined;
    const message = errObj?.message || `Request failed: ${result.response.status}`;
    throw new ApiClientError(result.response.status, message);
  }
  return result.data.data as T;
}
