import { useEffect, useMemo } from 'react';
import { useNavigate } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { apiData, API_PREFIX, getQueryClient } from '../lib/api';
import { esc } from '../lib/utils';
import type { AdminPost, Category, Comment, PaginatedResponse } from '../types';
import { Button } from '../components/Button';
import { StatusBadge } from '../components/StatusBadge';
import { PostsSkeleton } from '../components/Skeleton';
import { useI18n } from '../i18n';
import { useResponsive } from '../hooks/useResponsive';
import {
  IconFileText, IconCheckCircle, IconEdit, IconMessageSquare,
  IconPlus, IconEye,
} from '../components/Icons';

/* ═════════════ 工具函数 ═════════════ */

function formatDate(dateStr: string | null | undefined): string {
  return dateStr?.slice(0, 10) || '—';
}

interface DayBucket {
  label: string;
  count: number;
}

/** 计算最近 N 天的发布趋势（按 published_at 聚合，真实数据） */
function buildTrendBuckets(posts: AdminPost[], days = 7): DayBucket[] {
  const buckets: DayBucket[] = [];
  const today = new Date();
  for (let i = days - 1; i >= 0; i--) {
    const d = new Date(today);
    d.setDate(today.getDate() - i);
    const key = d.toISOString().slice(0, 10);
    buckets.push({ label: key, count: 0 });
  }
  const indexByDate = new Map(buckets.map((b, idx) => [b.label, idx]));
  for (const p of posts) {
    if (p.status !== 'published' || !p.published_at) continue;
    const idx = indexByDate.get(p.published_at.slice(0, 10));
    if (idx !== undefined) buckets[idx].count += 1;
  }
  return buckets;
}

/** 分类分布：按文章数量从高到低 */
function buildCategoryDistribution(posts: AdminPost[], categories: Category[]) {
  const counts = new Map<string, number>();
  for (const p of posts) {
    if (p.category_id) counts.set(p.category_id, (counts.get(p.category_id) ?? 0) + 1);
  }
  return categories
    .map((c) => ({ name: c.name, count: counts.get(c.id) ?? 0 }))
    .filter((c) => c.count > 0)
    .sort((a, b) => b.count - a.count);
}

/* ═════════════ 主组件 ═════════════ */
export default function Dashboard() {
  const { t, lang } = useI18n();
  const navigate = useNavigate();
  const { isMobile } = useResponsive();

  // 文章数据（用于统计 + 趋势 + 分类分布 + 最近文章）
  const { data: postsPayload, isLoading } = useQuery({
    queryKey: ['dashboard-posts'],
    queryFn: () =>
      apiData<PaginatedResponse<AdminPost>>(
        `${API_PREFIX}/admin/posts?page=1&page_size=100&content_type=post`
      ),
  });

  // 评论数据（用于最近动态）
  const { data: commentsPayload } = useQuery({
    queryKey: ['dashboard-comments'],
    queryFn: () =>
      apiData<PaginatedResponse<Comment>>(
        `${API_PREFIX}/admin/comments?page=1&page_size=6`
      ),
  });

  // 分类数据
  const { data: categories } = useQuery({
    queryKey: ['dashboard-categories'],
    queryFn: () => apiData<Category[]>(`${API_PREFIX}/categories`),
  });

  useEffect(() => {
    const handler = () => {
      getQueryClient().invalidateQueries({ queryKey: ['dashboard-posts'] });
      getQueryClient().invalidateQueries({ queryKey: ['dashboard-comments'] });
      getQueryClient().invalidateQueries({ queryKey: ['dashboard-categories'] });
    };
    window.addEventListener('colophon:ws_reconnected', handler);
    return () => window.removeEventListener('colophon:ws_reconnected', handler);
  }, []);

  const posts = useMemo(() => postsPayload?.items ?? [], [postsPayload]);
  const commentsTotal = commentsPayload?.pagination.total ?? 0;
  const catList = useMemo(() => categories ?? [], [categories]);

  const publishedCount = useMemo(
    () => posts.filter((p) => p.status === 'published').length,
    [posts]
  );
  const draftCount = useMemo(
    () => posts.filter((p) => p.status === 'draft').length,
    [posts]
  );
  // 活跃文章总数（排除需在回收站处理的已删除/回收项）
  const total = publishedCount + draftCount;

  const trend = useMemo(() => buildTrendBuckets(posts), [posts]);
  const maxTrend = useMemo(() => Math.max(1, ...trend.map((b) => b.count)), [trend]);
  const distribution = useMemo(
    () => buildCategoryDistribution(posts, catList),
    [posts, catList]
  );
  const maxDist = useMemo(() => Math.max(1, ...distribution.map((c) => c.count)), [distribution]);

  const recentPosts = useMemo(
    () =>
      [...posts]
        .filter((p) => p.status === 'published')
        .sort((a, b) => (b.published_at ?? '').localeCompare(a.published_at ?? ''))
        .slice(0, 5),
    [posts]
  );

  const latestDraft = posts.find(post => post.status === 'draft');
  const recentComments = commentsPayload?.items ?? [];

  if (isLoading && posts.length === 0) return <PostsSkeleton />;

  return (
    <>
      <section className="studio-dashboard-intro" aria-labelledby="studio-dashboard-title">
        <div>
          <p className="studio-dashboard-kicker">Colophon Studio</p>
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
          <IconEdit size={22} />
          <div>
            <p>{lang === 'zh' ? '接着写' : 'Continue writing'}</p>
            {latestDraft ? (
              <button type="button" onClick={() => navigate(`/posts/${latestDraft.id}/edit`)}>{latestDraft.title}</button>
            ) : <span>{lang === 'zh' ? '暂无草稿' : 'No drafts yet'}</span>}
          </div>
        </div>
      </section>

      {/* 统计卡片 */}
      <div className="stats-grid">
        <div className="stat-card">
          <div className="stat-label">{t('statPosts')}</div>
          <div className="stat-number">{total}</div>
          <div className="stat-meta">
            <IconFileText size={14} style={{ color: 'var(--muted-foreground)' }} />
            <span className="trend-label">{t('trendLabel')}</span>
          </div>
        </div>
        <div className="stat-card">
          <div className="stat-label">{t('statPublished')}</div>
          <div className="stat-number">{publishedCount}</div>
          <div className="stat-meta">
            <IconCheckCircle size={14} style={{ color: 'var(--success)' }} />
            <span className="trend-label">{t('trendLabel')}</span>
          </div>
        </div>
        <div className="stat-card">
          <div className="stat-label">{t('statDrafts')}</div>
          <div className="stat-number">{draftCount}</div>
          <div className="stat-meta">
            <IconEdit size={14} style={{ color: 'var(--warning)' }} />
            <span className="trend-label">{t('draftCount')}</span>
          </div>
        </div>
        <div className="stat-card">
          <div className="stat-label">{t('statComments')}</div>
          <div className="stat-number">{commentsTotal}</div>
          <div className="stat-meta">
            <IconMessageSquare size={14} style={{ color: 'var(--info)' }} />
            <span className="trend-label">{t('commentsTotal')}</span>
          </div>
        </div>
      </div>

      {/* 图表区：发布趋势 + 分类分布 */}
      <div className="charts-row">
        <div className="chart-card">
          <div className="card-header">
            <h4>{t('postingTrend')}</h4>
            <span className="text-muted text-xs">{lang === 'zh' ? '近 7 天 · 篇' : 'Last 7 days · posts'}</span>
          </div>
          <div className="bar-chart">
            {trend.map((b) => (
              <div key={b.label} className="bar-col">
                <div
                  className="bar"
                  style={{ height: `${(b.count / maxTrend) * 100}%` }}
                  title={`${b.label}: ${b.count}`}
                />
                <div className="bar-label">{b.label.slice(5)}</div>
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
              <span className="text-muted text-sm">{t('noCategories')}</span>
            </div>
          ) : (
            <div className="cat-list">
              {distribution.map((c, idx) => (
                <div className="cat-row" key={c.name}>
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
      <div className={isMobile ? '' : 'bottom-row'}>
        <div className="table-card">
          <div className="table-card-header">
            <h4>{t('recentPosts')}</h4>
            <a href="#" onClick={(e) => { e.preventDefault(); navigate('/posts'); }}>
              {t('viewAll')}
            </a>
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
                    <td><StatusBadge status={post.status} /></td>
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

      {/* 浏览量占位提示 */}
      <div style={{ marginTop: '16px', display: 'flex', alignItems: 'center', gap: '6px', color: 'var(--muted-foreground)', fontSize: '12px' }}>
        <IconEye size={14} />
        <span>{t('placeholderViews')}</span>
      </div>
    </>
  );
}
