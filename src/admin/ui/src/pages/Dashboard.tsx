import { useEffect, useMemo, useState } from 'react';
import studioCover from '../assets/studio-desk.jpg';
import { Link, useNavigate } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { apiData, API_PREFIX, getQueryClient } from '../lib/api';
import { esc } from '../lib/utils';
import type { components } from '../api/schema';
import { RuntimeStatus } from '../components/RuntimeStatus';
import { usePostCounts } from '../hooks/usePostCounts';
import type { Category, Comment, PaginatedResponse } from '../types';
import { Button } from '../components/Button';
import { StatusBadge } from '../components/StatusBadge';
import { PostsSkeleton } from '../components/Skeleton';
import { useI18n } from '../i18n';
import {
  IconFileText, IconCheckCircle, IconEdit, IconMessageSquare,
  IconPlus, IconExternalLink,
} from '../components/Icons';

/* ═════════════ 工具函数 ═════════════ */

function formatDate(dateStr: string | null | undefined): string {
  return dateStr?.slice(0, 10) || '—';
}

function buildTrendBuckets(overview: components['schemas']['PostOverview'], days: number) {
  const today = Date.parse(overview.today);
  return Array.from({ length: days }, (_, index) => {
    const label = new Date(today - (days - index - 1) * 86400000).toISOString().slice(0, 10);
    return { label, count: overview.trend[label] ?? 0 };
  });
}

export default function Dashboard() {
  const { t, lang } = useI18n();
  const navigate = useNavigate();
  const [days, setDays] = useState<7 | 30 | 90>(7);

  const { data: overview, isLoading, refetch } = useQuery({
    queryKey: ['dashboard-posts'],
    queryFn: () => apiData<components['schemas']['PostOverview']>('/admin/insights/overview'),
    staleTime: 0,
  });
  const { data: counts, isError: countsFailed } = usePostCounts('category');

  // 评论数据（用于最近动态）
  const { data: commentsPayload } = useQuery({
    queryKey: ['dashboard-comments'], staleTime: 0,
    queryFn: () =>
      apiData<PaginatedResponse<Comment>>(
        `${API_PREFIX}/admin/comments?page=1&page_size=6`
      ),
  });

  // 分类数据
  const { data: categories } = useQuery({
    queryKey: ['dashboard-categories'], staleTime: 0,
    queryFn: () => apiData<Category[]>(`${API_PREFIX}/categories`),
  });

  useEffect(() => {
    const handler = () => {
      getQueryClient().invalidateQueries({ queryKey: ['post-counts'] });
      getQueryClient().invalidateQueries({ queryKey: ['dashboard-posts'] });
      getQueryClient().invalidateQueries({ queryKey: ['dashboard-comments'] });
      getQueryClient().invalidateQueries({ queryKey: ['dashboard-categories'] });
    };
    window.addEventListener('colophon:ws_reconnected', handler);
    return () => window.removeEventListener('colophon:ws_reconnected', handler);
  }, []);

  const distribution = useMemo(() => (categories ?? [])
    .map(c => ({ id: c.id, name: c.name, count: counts?.[c.id] ?? 0 }))
    .filter(c => c.count > 0)
    .sort((a, b) => b.count - a.count), [categories, counts]);
  const maxDist = distribution[0]?.count ?? 1;
  if (isLoading) return <PostsSkeleton />;
  if (!overview) return <><RuntimeStatus /><div role="alert">
    {lang === 'zh' ? '无法获取文章统计' : 'Unable to load article statistics'}
    <Button onClick={() => void refetch()}>{lang === 'zh' ? '重试' : 'Retry'}</Button>
  </div></>;
  const trend = buildTrendBuckets(overview, days);
  const maxTrend = Math.max(1, ...trend.map(b => b.count));
  const { recent: recentPosts, draft: latestDraft } = overview;
  const commentsTotal = commentsPayload?.pagination.total;
  const recentComments = commentsPayload?.items ?? [];

  return (
    <>
      <section className="studio-dashboard-intro" aria-labelledby="studio-dashboard-title">
        <div>
          <h1 id="studio-dashboard-title">{t('dashboard')}</h1>
          <p>{t('subtitle')}</p>
          <div className="studio-page-actions">
            <Button onClick={() => navigate('/posts/new')}><IconPlus /> {t('newPost')}</Button>
            <Button variant="ghost" onClick={() => navigate('/themes/home-layout')}>
              {lang === 'zh' ? '编排首页' : 'Arrange homepage'}
            </Button>
          </div>
        </div>
        <div className="studio-dashboard-draft">
          <img src={studioCover} alt="" width="960" height="480" />
          <div className="dashboard-draft-caption">
            <IconEdit size={18} />
            <div>
              <p>{lang === 'zh' ? '接着写' : 'Continue writing'}</p>
              {latestDraft ? (
                <Link to={`/posts/${latestDraft.id}/edit`}>{latestDraft.title}</Link>
              ) : (
                <Link to="/posts/new">{t('newPost')}</Link>
              )}
            </div>
            <IconExternalLink size={16} />
          </div>
        </div>
      </section>

      <RuntimeStatus />
      <div className="stats-grid">
        {[
          { label: t('statPosts'), value: overview.total, icon: IconFileText, path: '/posts' },
          { label: t('statPublished'), value: overview.published, icon: IconCheckCircle, path: '/posts?status=published' },
          { label: t('statDrafts'), value: overview.drafts, icon: IconEdit, path: '/posts?status=draft' },
          { label: t('statComments'), value: commentsTotal, icon: IconMessageSquare, path: '/comments' },
        ].map(item => (
          <Link key={item.path} to={item.path} className="stat-card">
            <div className="dashboard-stat-label"><span>{item.label}</span><item.icon size={15} /></div>
            <div className="stat-number">{item.value?.toLocaleString(lang) ?? '—'}</div>
          </Link>
        ))}
      </div>
      {/* 图表区：发布趋势 + 分类分布 */}
      <div className="charts-row">
        <div className="chart-card">
          <div className="card-header">
            <h4>{t('postingTrend')}</h4>
            <div className="collection-segments dashboard-ranges" aria-label={lang === 'zh' ? '统计时段' : 'Date range'} role="group">
              {([7, 30, 90] as const).map(range => (
                <button type="button" key={range} aria-pressed={days === range}
                  onClick={() => setDays(range)}>{lang === 'zh' ? `近 ${range} 天` : `${range} days`}</button>
              ))}
            </div>
          </div>
          <div className="bar-chart dashboard-trend" aria-label={t('postingTrend')} role="img">
            {trend.map((b, index) => (
              <div key={b.label} className="bar-col">
                <div
                  className="bar"
                  style={{ height: `${(b.count / maxTrend) * 100}%` }}
                  title={`${b.label}: ${b.count}`}
                />
                {(days === 7 || index === 0 || index === trend.length - 1) && <div className="bar-label">{b.label.slice(5)}</div>}
              </div>
            ))}
          </div>
        </div>

        <div className="chart-card">
          <div className="card-header">
            <h4>{t('categoryDistribution')}</h4>
            <span className="text-muted text-xs">{t('statCategories')}</span>
          </div>
          {distribution.length === 0 ? (
            <div style={{ padding: '32px 0', textAlign: 'center' }}>
              <span className="text-muted text-sm">{countsFailed ? (lang === 'zh' ? '分类统计获取失败' : 'Counts unavailable') : t('noCategories')}</span>
            </div>
          ) : (
            <div className="cat-list">
              {distribution.map((c, idx) => (
                <div className="cat-row" key={c.id}>
                  <div className="cat-row-top">
                    <span className="cat-name">{esc(c.name)}</span>
                    <span className="cat-pct">{c.count}</span>
                  </div>
                  <div className="cat-bar-track">
                    <div
                      className="cat-bar"
                      style={{
                        width: `${(c.count / maxDist) * 100}%`,
                        background: `var(--chart-${(idx % 5) + 1})`,
                      }}
                    />
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* 底部：最近文章 + 最近动态 */}
      <div className="bottom-row dashboard-activity">
        <div className="table-card">
          <div className="table-card-header">
            <h4>{t('recentPosts')}</h4>
            <Link to="/posts">{t('viewAll')}</Link>
          </div>
          <div className="table-wrap">
            <table className="posts-table">
              <thead>
                <tr>
                  <th>{t('title_col')}</th>
                  <th style={{ width: '90px' }}>{t('statusLabel')}</th>
                  <th className="col-views" style={{ width: '120px' }}>{t('publishTimeLabel')}</th>
                </tr>
              </thead>
              <tbody>
                {recentPosts.length > 0 ? recentPosts.map((post) => (
                  <tr key={post.id}>
                    <td>
                      <button
                        onClick={() => navigate(`/posts/${post.id}/edit`)}
                        title={post.title}
                        style={{
                          display: 'inline-flex', alignItems: 'center', gap: '7px',
                          fontSize: '13px', fontWeight: 500, color: 'var(--foreground)',
                          maxWidth: '240px', overflow: 'hidden', textDecoration: 'none',
                          background: 'none', border: 'none', cursor: 'pointer', padding: 0,
                          whiteSpace: 'nowrap', textOverflow: 'ellipsis',
                        }}
                      >
                        {esc(post.title)}
                      </button>
                    </td>
                    <td><StatusBadge status="published" /></td>
                    <td className="col-views">{formatDate(post.published_at)}</td>
                  </tr>
                )) : (
                  <tr>
                    <td colSpan={3} style={{ textAlign: 'center', color: 'var(--muted-foreground)', padding: '28px 16px' }}>
                      {t('noData')}
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </div>

        <div className="activity-card">
          <div className="activity-card-header">
            <h4>{t('recentComments')}</h4>
          </div>
          <div className="activity-list">
            {recentComments.length > 0 ? recentComments.map((c) => (
              <div className="activity-item" key={c.id}>
                <div className="activity-avatar av-blue">
                  {(c.display_name || c.username).charAt(0).toUpperCase()}
                </div>
                <div className="activity-content">
                  <div className="activity-text">
                    <b>{esc(c.display_name || c.username)}</b> {t('activityComment')}
                  </div>
                  <div className="activity-time" style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                    {esc(c.post_title || '')}
                  </div>
                  <div className="activity-time">{formatDate(c.created_at)}</div>
                </div>
              </div>
            )) : (
              <div style={{ padding: '28px 16px', textAlign: 'center' }}>
                <span className="text-muted text-sm">{t('noData')}</span>
              </div>
            )}
          </div>
        </div>
      </div>

    </>
  );
}
