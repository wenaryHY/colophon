import { useQuery } from '@tanstack/react-query';
import type { components } from '../api/schema';
import { useI18n } from '../i18n';
import { apiData } from '../lib/api';

function duration(seconds: number, zh: boolean) {
  const minutes = Math.floor(seconds / 60);
  if (!minutes) return seconds + (zh ? ' 秒' : 's');
  const hours = Math.floor(minutes / 60);
  return (hours ? hours + (zh ? ' 小时 ' : 'h ') : '') + minutes % 60 + (zh ? ' 分钟' : 'm');
}

export function RuntimeStatus() {
  const zh = useI18n().lang === 'zh';
  const { data, isError, isFetching, refetch } = useQuery({
    queryKey: ['runtime-sample'],
    queryFn: () => apiData<components['schemas']['RuntimeSample']>('/admin/insights/runtime'),
    refetchInterval: 15000,
    staleTime: 0,
    retry: false,
  });
  const status = (ok: boolean | undefined) => ok === undefined ? '—' :
    ok ? (zh ? '正常' : 'Online') : (zh ? '异常' : 'Error');
  const sample = isError ? undefined : data;
  return (
    <section className="runtime-status" aria-label={zh ? '运行状态' : 'Service health'}>
      <div className="runtime-summary">
        <strong data-online={sample && sample.database && sample.search}>
          {isError ? (zh ? '状态获取失败' : 'Status unavailable') :
            !sample ? (zh ? '检测中…' : 'Checking…') :
              sample.database && sample.search ? (zh ? '服务正常' : 'Healthy') : (zh ? '服务异常' : 'Degraded')}
        </strong>
        <button type="button" disabled={isFetching} onClick={() => void refetch()}>{zh ? '刷新' : 'Refresh'}</button>
      </div>
      <span>{zh ? '常驻内存' : 'RSS'} <b>{sample?.rss_bytes ? (sample.rss_bytes / 1048576).toFixed(1) + ' MiB' : '—'}</b></span>
      <span>{zh ? '已运行' : 'Uptime'} <b>{sample?.uptime_seconds != null ? duration(sample.uptime_seconds, zh) : '—'}</b></span>
      <span>SQLite <b>{status(sample?.database)}</b></span>
      <span>FTS5 <b>{status(sample?.search)}</b></span>
    </section>
  );
}
