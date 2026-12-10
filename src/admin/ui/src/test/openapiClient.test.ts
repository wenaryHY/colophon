import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  apiClient,
  clearAccessToken,
  getAccessToken,
  setAccessToken,
  setOnAuthExpired,
  unwrapApiData,
} from '../api/client';

describe('openapi-fetch apiClient middleware', () => {
  const originalFetch = globalThis.fetch;

  beforeEach(() => {
    clearAccessToken();
    setOnAuthExpired(null);
  });

  afterEach(() => {
    globalThis.fetch = originalFetch;
    vi.restoreAllMocks();
  });

  it('attaches Bearer token and unwraps typed response data', async () => {
    setAccessToken('initial-token');

    const fetchMock = vi.fn(async (input: RequestInfo | URL) => {
      const req = input as Request;
      expect(req.headers.get('Authorization')).toBe('Bearer initial-token');
      return new Response(
        JSON.stringify({
          code: 0,
          message: 'ok',
          data: {
            id: 'u1',
            username: 'admin',
            email: 'admin@example.com',
            display_name: 'Admin',
            avatar_media_id: null,
            bio: null,
            role: 'admin',
            status: 'active',
            theme_preference: 'system',
            language: 'zh',
            created_at: '2026-01-01T00:00:00Z',
            updated_at: '2026-01-01T00:00:00Z',
          },
          request_id: 'req-1',
        }),
        { status: 200, headers: { 'Content-Type': 'application/json' } }
      );
    });
    globalThis.fetch = fetchMock as unknown as typeof fetch;

    const result = await apiClient.GET('/api/v1/me');
    const user = await unwrapApiData(result);
    expect(user.username).toBe('admin');
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });

  it('refreshes token on 401 and retries request with new token', async () => {
    setAccessToken('expired-token');
    let callCount = 0;

    const fetchMock = vi.fn(async (input: RequestInfo | URL) => {
      callCount += 1;
      const url = input instanceof Request ? input.url : String(input);
      if (url.endsWith('/api/v1/auth/refresh')) {
        return new Response(
          JSON.stringify({
            code: 0,
            message: 'ok',
            data: { access_token: 'fresh-token' },
            request_id: 'req-refresh',
          }),
          { status: 200, headers: { 'Content-Type': 'application/json' } }
        );
      }
      const req = input as Request;
      if (callCount === 1) {
        expect(req.headers.get('Authorization')).toBe('Bearer expired-token');
        return new Response(JSON.stringify({ code: 401, message: 'Unauthorized' }), {
          status: 401,
          headers: { 'Content-Type': 'application/json' },
        });
      }
      expect(req.headers.get('Authorization')).toBe('Bearer fresh-token');
      return new Response(
        JSON.stringify({
          code: 0,
          message: 'ok',
          data: [],
          request_id: 'req-retry',
        }),
        { status: 200, headers: { 'Content-Type': 'application/json' } }
      );
    });
    globalThis.fetch = fetchMock as unknown as typeof fetch;

    const result = await apiClient.GET('/api/v1/admin/backup/list');
    const backups = await unwrapApiData(result);
    expect(backups).toEqual([]);
    expect(getAccessToken()).toBe('fresh-token');
    expect(fetchMock).toHaveBeenCalledTimes(3);
  });

  it('invokes onAuthExpired when refresh fails after 401', async () => {
    setAccessToken('expired-token');
    const onExpired = vi.fn();
    setOnAuthExpired(onExpired);

    const fetchMock = vi.fn(async (input: RequestInfo | URL) => {
      const url = input instanceof Request ? input.url : String(input);
      if (url.endsWith('/api/v1/auth/refresh')) {
        return new Response(JSON.stringify({ code: 401, message: 'expired' }), { status: 401 });
      }
      return new Response(JSON.stringify({ code: 401, message: 'Unauthorized' }), { status: 401 });
    });
    globalThis.fetch = fetchMock as unknown as typeof fetch;

    const result = await apiClient.GET('/api/v1/admin/backup/list');
    await expect(unwrapApiData(result)).rejects.toMatchObject({ status: 401 });
    expect(onExpired).toHaveBeenCalledTimes(1);
    expect(getAccessToken()).toBeNull();
  });
});
