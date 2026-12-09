import { useState } from 'react';
import { useAuth } from '../contexts/AuthContext';
import { useI18n } from '../i18n';
import { useSlots } from '../lib/slots';
import { useTheme } from '../themes/ThemeProvider';
import {
  IconFileText, IconFolderOpen, IconTag, IconMessageSquare,
  IconUpload, IconSettings, IconUser, IconLogOut, IconPalette,
  IconTrash2, IconPackage, IconZap, IconWebhook, IconKey, IconX, IconDatabase,
  IconLayoutDashboard, IconSun, IconMoon,
} from './Icons';

// 导航配置类型
interface NavItemConfig {
  key: string;
  icon: React.FC<{ size?: number }>;
  labelKey: string;
}

interface NavGroupConfig {
  sectionKey: string;
  items: NavItemConfig[];
}

// hover 预加载页面 chunk
const prefetchPages: Record<string, () => void> = {
  dashboard: () => import('../pages/Dashboard'),
  posts: () => import('../pages/Posts'),
  categories: () => import('../pages/Categories'),
  tags: () => import('../pages/Tags'),
  comments: () => import('../pages/CommentsV2'),
  settings: () => import('../pages/Settings'),
  'fab-settings': () => import('../pages/FabSettings'),
  upload: () => import('../pages/Upload'),
  themes: () => import('../pages/Themes'),
  trash: () => import('../pages/RecycleBin'),
  'media-categories': () => import('../pages/MediaCategories'),
  plugins: () => import('../pages/PluginManager'),
  webhooks: () => import('../pages/Webhooks'),
  'api-keys': () => import('../pages/ApiKeys'),
  backups: () => import('../pages/Backups'),
};

// 导航配置（key 用于匹配路由，labelKey 用于翻译）— 内容组先仪表盘再文章
const navConfig: NavGroupConfig[] = [
  {
    sectionKey: 'content',
    items: [
      { key: 'dashboard', icon: IconLayoutDashboard, labelKey: 'dashboard' },
      { key: 'posts', icon: IconFileText, labelKey: 'posts' },
      { key: 'categories', icon: IconFolderOpen, labelKey: 'categories' },
      { key: 'tags', icon: IconTag, labelKey: 'tags' },
      { key: 'comments', icon: IconMessageSquare, labelKey: 'comments' },
    ],
  },
  {
    sectionKey: 'system',
    items: [
      { key: 'upload', icon: IconUpload, labelKey: 'upload' },
      { key: 'media-categories', icon: IconFolderOpen, labelKey: 'mediaCategories' },
      { key: 'themes', icon: IconPalette, labelKey: 'themes' },
      { key: 'plugins', icon: IconPackage, labelKey: 'plugins' },
      { key: 'webhooks', icon: IconWebhook, labelKey: 'webhooks' },
      { key: 'api-keys', icon: IconKey, labelKey: 'apiKeys' },
      { key: 'trash', icon: IconTrash2, labelKey: 'trash' },
      { key: 'backups', icon: IconDatabase, labelKey: 'backups' },
      { key: 'settings', icon: IconSettings, labelKey: 'settings' },
      { key: 'fab-settings', icon: IconZap, labelKey: 'fabSettings' },
    ],
  },
];

interface SidebarProps {
  activePage: string;
  onNavigate: (page: string) => void;
  mobileOpen: boolean;
  setMobileOpen: (open: boolean) => void;
  isMobile: boolean;
  isTablet: boolean;
  isDesktop: boolean;
}

/** 计算侧边栏当前 CSS 宽度（桌面 232px / 平板折叠 64px / 移动抽屉 280px） */
function getSidebarWidth({
  isMobile, isTablet, mobileOpen, isExpanded,
}: {
  isMobile: boolean; isTablet: boolean; mobileOpen: boolean; isExpanded: boolean;
}): string {
  if (isMobile) {
    return mobileOpen ? '280px' : '0px';
  }
  if (isTablet) {
    return isExpanded ? '232px' : '64px';
  }
  return '232px';
}

/** 侧边栏 —— 桌面全宽 | 平板仅图标 hover 展开 | 移动端 overlay drawer */
export function Sidebar({
  activePage,
  onNavigate,
  mobileOpen,
  setMobileOpen,
  isMobile,
  isTablet,
  isDesktop,
}: SidebarProps) {
  const { user, logout } = useAuth();
  const { lang, setLang, t } = useI18n();
  const { slots } = useSlots();
  const { theme, toggleTheme } = useTheme();
  const menuSlots = slots.filter(s => s.target === 'sidebar.menu_item');

  // 平板 hover 展开状态
  const [isExpanded, setIsExpanded] = useState(false);

  const sidebarWidth = getSidebarWidth({ isMobile, isTablet, mobileOpen, isExpanded });

  // 是否显示文字内容：桌面全宽 / 平板展开 / 移动端始终显示
  const showText = isDesktop || (isTablet && isExpanded) || isMobile;

  const navItemBase: React.CSSProperties = {
    width: '100%',
    display: 'flex',
    alignItems: 'center',
    gap: showText ? '10px' : '0',
    justifyContent: showText ? 'flex-start' : 'center',
    height: '36px',
    padding: showText ? '0 12px' : '0',
    borderRadius: 'var(--radius-md)',
    border: 'none',
    background: 'transparent',
    color: 'var(--sidebar-foreground)',
    fontSize: '13px',
    fontWeight: 500,
    cursor: 'pointer',
    transition: 'background var(--transition-fast), color var(--transition-fast)',
    marginBottom: '1px',
    textAlign: showText ? 'left' : 'center',
    position: 'relative',
    textDecoration: 'none',
  };

  return (
    <aside
      style={{
        width: sidebarWidth,
        background: 'var(--sidebar)',
        borderRight: '1px solid var(--sidebar-border)',
        display: 'flex',
        flexDirection: 'column',
        flexShrink: 0,
        height: '100vh',
        overflowY: isMobile || isTablet || isExpanded ? 'auto' : 'hidden',
        overflowX: 'hidden',
        position: 'relative',
        zIndex: 10,
        transition: 'width 0.2s ease',
        ...(isMobile && mobileOpen
          ? {
              position: 'fixed',
              zIndex: 1000,
              left: 0,
              top: 0,
              bottom: 0,
              width: '280px',
              boxShadow: '4px 0 24px rgba(0,0,0,0.25)',
            }
          : {}),
      }}
      onMouseEnter={() => {
        if (isTablet) setIsExpanded(true);
      }}
      onMouseLeave={() => {
        if (isTablet) setIsExpanded(false);
      }}
    >
      {/* ── 顶部品牌区 —— 设计稿 "C" logo + Colophon ── */}
      <div
        onClick={() => { onNavigate('dashboard'); if (isMobile) setMobileOpen(false); }}
        style={{
          height: '56px',
          display: 'flex',
          alignItems: 'center',
          gap: showText ? '10px' : '0',
          justifyContent: showText ? 'flex-start' : 'center',
          padding: showText ? '0 20px' : '0',
          borderBottom: '1px solid var(--sidebar-border)',
          flexShrink: 0,
          cursor: 'pointer',
        }}
      >
        <div style={{
          width: '28px',
          height: '28px',
          background: 'var(--sidebar-primary)',
          color: 'var(--sidebar-primary-foreground)',
          borderRadius: 'var(--radius-md)',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          fontWeight: 700,
          fontSize: '14px',
          flexShrink: 0,
          fontFamily: 'var(--font-sans)',
        }}>
          C
        </div>
        {showText && (
          <span style={{
            fontSize: '15px',
            fontWeight: 600,
            color: 'var(--sidebar-foreground)',
            letterSpacing: '-0.01em',
            whiteSpace: 'nowrap',
          }}>
            Colophon
          </span>
        )}
        {/* 移动端关闭按钮 */}
        {isMobile && mobileOpen && (
          <button
            onClick={(e) => { e.stopPropagation(); setMobileOpen(false); }}
            style={{
              marginLeft: 'auto',
              width: '32px',
              height: '32px',
              borderRadius: 'var(--radius-md)',
              border: 'none',
              background: 'transparent',
              color: 'var(--sidebar-muted)',
              cursor: 'pointer',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
            }}
          >
            <IconX />
          </button>
        )}
      </div>

      {/* ── 导航 —— 分组标签 + 图标文字，active 高亮 ── */}
      <nav style={{ flex: 1, padding: showText ? '12px 8px' : '12px 6px', overflowY: 'auto' }}>
        {navConfig.map(group => (
          <div key={group.sectionKey}>
            {/* 分组标题 */}
            {showText && (
              <div style={{
                fontSize: '11px',
                fontWeight: 500,
                color: 'var(--sidebar-muted)',
                textTransform: 'uppercase',
                letterSpacing: '0.06em',
                padding: '8px 12px 6px',
              }}>
                {t(group.sectionKey)}
              </div>
            )}
            {/* 菜单项 */}
            {group.items.map(item => {
              const isActive = activePage === item.key;
              const IconComponent = item.icon;
              return (
                <button
                  key={item.key}
                  onClick={() => { onNavigate(item.key); if (isMobile) setMobileOpen(false); }}
                  style={{
                    ...navItemBase,
                    background: isActive ? 'var(--sidebar-accent)' : 'transparent',
                    color: isActive ? 'var(--sidebar-accent-foreground)' : 'var(--sidebar-foreground)',
                    fontWeight: isActive ? 600 : 500,
                  }}
                  onMouseEnter={e => {
                    if (!isActive) {
                      prefetchPages[item.key]?.();
                      e.currentTarget.style.background = 'var(--muted)';
                    }
                  }}
                  onMouseLeave={e => {
                    if (!isActive) e.currentTarget.style.background = 'transparent';
                  }}
                >
                  <span style={{
                    width: '18px',
                    height: '18px',
                    flexShrink: 0,
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'center',
                  }}>
                    <IconComponent />
                  </span>
                  {showText && <span style={{ flex: 1, whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>{t(item.labelKey)}</span>}
                </button>
              );
            })}
          </div>
        ))}
      </nav>

      {/* ── 底部：分隔线 + 用户区 ── */}
      <div style={{
        borderTop: '1px solid var(--sidebar-border)',
        padding: showText ? '12px 8px' : '8px 6px',
      }}>
        {/* 主题切换 + 语言切换 */}
        {showText && (
          <div style={{
            display: 'flex',
            alignItems: 'center',
            gap: '4px',
            padding: '0 8px 12px',
          }}>
            <button
              onClick={toggleTheme}
              title={theme === 'dark' ? t('lightMode') : t('darkMode')}
              style={{
                display: 'inline-flex',
                alignItems: 'center',
                gap: '8px',
                height: '32px',
                padding: '0 12px',
                borderRadius: 'var(--radius-md)',
                border: 'none',
                background: 'transparent',
                color: 'var(--sidebar-muted)',
                fontSize: '12px',
                fontWeight: 500,
                cursor: 'pointer',
                transition: 'background var(--transition-fast), color var(--transition-fast)',
              }}
              onMouseEnter={e => { e.currentTarget.style.background = 'var(--muted)'; e.currentTarget.style.color = 'var(--sidebar-foreground)'; }}
              onMouseLeave={e => { e.currentTarget.style.background = 'transparent'; e.currentTarget.style.color = 'var(--sidebar-muted)'; }}
            >
              {theme === 'dark' ? <IconSun size={16} /> : <IconMoon size={16} />}
              <span>{theme === 'dark' ? t('lightMode') : t('darkMode')}</span>
            </button>
            <div style={{ display: 'flex', gap: '2px', marginLeft: 'auto' }}>
              {(['zh', 'en'] as const).map((l) => (
                <button
                  key={l}
                  onClick={() => setLang(l)}
                  style={{
                    height: '28px',
                    padding: '0 10px',
                    borderRadius: 'var(--radius-sm)',
                    border: 'none',
                    background: lang === l ? 'var(--sidebar-accent)' : 'transparent',
                    color: lang === l ? 'var(--sidebar-accent-foreground)' : 'var(--sidebar-muted)',
                    fontSize: '12px',
                    fontWeight: lang === l ? 600 : 400,
                    cursor: 'pointer',
                    transition: 'all var(--transition-fast)',
                  }}
                >
                  {l === 'zh' ? t('langZh') : t('langEn')}
                </button>
              ))}
            </div>
          </div>
        )}

        {/* 用户信息 */}
        <div style={{
          display: 'flex',
          alignItems: 'center',
          gap: showText ? '10px' : '0',
          justifyContent: showText ? 'flex-start' : 'center',
          padding: showText ? '8px 12px' : '8px 0',
        }}>
          <div style={{
            width: '32px', height: '32px', borderRadius: '50%',
            background: 'var(--sidebar-primary)',
            color: 'var(--sidebar-primary-foreground)',
            display: 'flex', alignItems: 'center', justifyContent: 'center',
            flexShrink: 0,
            fontSize: '12px', fontWeight: 600,
          }}>
            {user?.display_name?.charAt(0)?.toUpperCase() || <IconUser size={16} />}
          </div>
          {showText && (
            <div style={{ flex: 1, minWidth: 0 }}>
              <div style={{
                fontSize: '13px',
                fontWeight: 500,
                color: 'var(--sidebar-foreground)',
                overflow: 'hidden',
                textOverflow: 'ellipsis',
                whiteSpace: 'nowrap',
                lineHeight: 1.3,
              }}>
                {user?.display_name || t('admin')}
              </div>
              <div style={{ fontSize: '11px', color: 'var(--sidebar-muted)', lineHeight: 1.3 }}>
                {user?.role === 'admin' ? t('admin') : t('member')}
              </div>
            </div>
          )}
        </div>

        {/* 访问前台 */}
        <a
          href={window.location.origin + '/'}
          target="_blank"
          rel="noopener noreferrer"
          style={{
            width: '100%',
            display: 'flex',
            alignItems: 'center',
            justifyContent: showText ? 'flex-start' : 'center',
            gap: showText ? '8px' : '0',
            height: '36px',
            padding: showText ? '0 12px' : '0',
            borderRadius: 'var(--radius-md)',
            color: 'var(--sidebar-muted)',
            fontSize: '13px',
            fontWeight: 500,
            textDecoration: 'none',
            transition: 'all var(--transition-fast)',
            marginTop: '4px',
          }}
          onMouseEnter={e => {
            e.currentTarget.style.background = 'var(--muted)';
            e.currentTarget.style.color = 'var(--sidebar-primary)';
          }}
          onMouseLeave={e => {
            e.currentTarget.style.background = 'transparent';
            e.currentTarget.style.color = 'var(--sidebar-muted)';
          }}
        >
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
            <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>
            <polyline points="15 3 21 3 21 9"/>
            <line x1="10" y1="14" x2="21" y2="3"/>
          </svg>
          {showText && <span>{t('visitSite')}</span>}
        </a>

        {/* 插件菜单项 */}
        {menuSlots.map(s => (
          <a
            key={s.plugin_name}
            href={s.entry}
            target="_blank"
            rel="noopener noreferrer"
            style={{
              width: '100%',
              display: 'flex',
              alignItems: 'center',
              justifyContent: showText ? 'flex-start' : 'center',
              gap: showText ? '8px' : '0',
              height: '36px',
              padding: showText ? '0 12px' : '0',
              borderRadius: 'var(--radius-md)',
              color: 'var(--sidebar-muted)',
              fontSize: '13px',
              fontWeight: 500,
              textDecoration: 'none',
              transition: 'all var(--transition-fast)',
            }}
            onMouseEnter={e => {
              e.currentTarget.style.background = 'var(--muted)';
              e.currentTarget.style.color = 'var(--sidebar-primary)';
            }}
            onMouseLeave={e => {
              e.currentTarget.style.background = 'transparent';
              e.currentTarget.style.color = 'var(--sidebar-muted)';
            }}
          >
            {showText ? s.label : (s.label.charAt(0).toUpperCase())}
          </a>
        ))}

        {/* 退出 */}
        <button
          onClick={() => void logout()}
          style={{
            width: '100%',
            display: 'flex',
            alignItems: 'center',
            justifyContent: showText ? 'flex-start' : 'center',
            gap: showText ? '8px' : '0',
            height: '36px',
            padding: showText ? '0 12px' : '0',
            borderRadius: 'var(--radius-md)',
            border: 'none',
            background: 'transparent',
            color: 'var(--sidebar-muted)',
            fontSize: '13px',
            fontWeight: 500,
            cursor: 'pointer',
            transition: 'all var(--transition-fast)',
            marginTop: '4px',
          }}
          onMouseEnter={e => {
            e.currentTarget.style.background = 'var(--muted)';
            e.currentTarget.style.color = 'var(--md-error)';
          }}
          onMouseLeave={e => {
            e.currentTarget.style.background = 'transparent';
            e.currentTarget.style.color = 'var(--sidebar-muted)';
          }}
        >
          <IconLogOut />
          {showText && <span>{t('logout')}</span>}
        </button>
      </div>
    </aside>
  );
}