import { useEffect, useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { useI18n } from '../i18n';
import { IconExternalLink, IconMenu, IconPlus, IconSearch } from './Icons';
import { Modal } from './Modal';
import { adminNavigation } from './adminNavigation';

export function AdminHeader({ mobile, drawerOpen, openDrawer }: {
  mobile: boolean;
  drawerOpen: boolean;
  openDrawer: () => void;
}) {
  const { lang, t } = useI18n();
  const [searchOpen, setSearchOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [highlight, setHighlight] = useState(0);
  const navigate = useNavigate();
  const searchLabel = lang === 'zh' ? '快速跳转' : 'Quick navigation';
  const commands = adminNavigation
    .map(item => ({ ...item, label: t(item.label) }))
    .filter(item => `${item.label} ${item.path}`.toLowerCase().includes(query.trim().toLowerCase()));
  const focused = Math.min(highlight, commands.length - 1);

  function select(path: string) {
    setSearchOpen(false);
    navigate(path);
  }

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (event.defaultPrevented || event.isComposing || event.repeat ||
          !((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') ||
          document.querySelector('dialog[open]')) return;
      event.preventDefault();
      setQuery('');
      setHighlight(0);
      setSearchOpen(true);
    }
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  return (
    <header className="studio-header">
      <div className="studio-header-start">
        {mobile && (
          <button type="button" className="studio-icon" onClick={openDrawer}
            aria-label={lang === 'zh' ? '打开导航' : 'Open navigation'} aria-expanded={drawerOpen} aria-haspopup="dialog">
            <IconMenu size={20} />
          </button>
        )}
        <button type="button" className="studio-search" aria-label={searchLabel} aria-haspopup="dialog"
          onClick={() => { setQuery(''); setHighlight(0); setSearchOpen(true); }}>
          <IconSearch size={18} />
          <span>{searchLabel}</span>
          <kbd>{/Mac|iPhone|iPad/i.test(navigator.platform) ? '⌘ K' : 'Ctrl K'}</kbd>
        </button>
      </div>
      <div className="studio-header-end">
        <a href="/" target="_blank" rel="noopener noreferrer" className="studio-site" aria-label={t('visitSite')}>
          <IconExternalLink size={17} /> <span>{t('visitSite')}</span>
        </a>
        <Link className="studio-create" to="/posts/new"><IconPlus size={18} /> {t('newPost')}</Link>
      </div>
      <Modal open={searchOpen} onClose={() => setSearchOpen(false)} title={searchLabel}>
        <input className="studio-command-input" data-initial-focus aria-label={searchLabel}
          placeholder={lang === 'zh' ? '输入后台模块名称…' : 'Find an admin page…'}
          value={query} onChange={event => { setQuery(event.target.value); setHighlight(0); }}
          onKeyDown={event => {
            if (event.nativeEvent.isComposing || commands.length === 0) return;
            if (event.key === 'Enter') {
              event.preventDefault();
              select(commands[focused].path);
            } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
              event.preventDefault();
              const next = (focused + (event.key === 'ArrowDown' ? 1 : -1) + commands.length) % commands.length;
              setHighlight(next);
              document.getElementById(`studio-command-${next}`)?.scrollIntoView({ block: 'nearest' });
            }
          }} />
        <ul className="studio-commands">
          {commands.map(({ label, path }, index) => (
            <li key={path}>
              <button type="button" id={`studio-command-${index}`} data-highlighted={index === focused}
                onClick={() => select(path)}>{label}<span aria-hidden="true">↗</span></button>
            </li>
          ))}
        </ul>
        {commands.length === 0 && <p role="status" className="studio-command-empty">{lang === 'zh' ? '没有匹配的页面' : 'No matching pages'}</p>}
      </Modal>
    </header>
  );
}
