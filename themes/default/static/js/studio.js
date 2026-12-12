(() => {
  const zh = document.documentElement.lang.startsWith('zh');
  const menu = document.querySelector('#store-menu');
  const dialog = document.querySelector('#finder');
  const field = dialog.querySelector('input');
  const results = dialog.querySelector('#matches');
  const message = dialog.querySelector('[role=status]');
  const status = document.querySelector('#store-status');
  let timeout, timer, pending;
  function notify(text) {
    clearTimeout(timeout);
    status.textContent = text;
    timeout = setTimeout(() => {status.textContent = '';}, 2300);
  }
  function open() {
    if (dialog.open) return;
    menu.open = false;
    dialog.showModal();
    field.select();
  }
  document.querySelectorAll('[data-search]').forEach(a => a.addEventListener('click', e => {
    if (e.ctrlKey || e.metaKey || e.shiftKey) return;
    e.preventDefault();
    open();
  }));
  document.addEventListener('keydown', e => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      open();
    }
    if (e.key === 'Escape' && dialog.open) {
      e.preventDefault();
      dialog.close();
    }
    if (e.key === 'Escape' && menu.open) {
      menu.open = false;
      menu.querySelector('summary').focus();
    }
  });
  document.addEventListener('click', e => {if (!menu.contains(e.target)) menu.open = false;});
  dialog.querySelector('button[type=button]').onclick = () => dialog.close();
  dialog.onclick = e => {if (e.target === dialog) dialog.close();};
  function cancel() {
    clearTimeout(timer);
    pending?.abort();
    message.textContent = '';
  }
  dialog.onclose = cancel;
  field.oninput = () => {
    cancel();
    results.replaceChildren();
    const keyword = field.value.trim();
    if (!keyword) return;
    const controller = new AbortController();
    pending = controller;
    timer = setTimeout(async () => {
      message.textContent = zh ? '检索中…' : 'Searching…';
      try {
        const r = await fetch('/api/v1/search?' + new URLSearchParams({keyword}), {signal: controller.signal});
        const {data} = await r.json();
        if (controller.signal.aborted) return;
        if (!r.ok || !data?.items) throw Error();
        message.textContent = data.items.length ? '' : (zh ? '没有匹配的内容' : 'No results');
        for (const item of data.items.slice(0,6)) {
          const link = document.createElement('a');
          link.href = (item.content_type === 'page' ? '/pages/' : '/posts/') + encodeURIComponent(item.slug);
          link.textContent = item.title;
          results.append(link);
        }
      } catch {
        if (!controller.signal.aborted) message.textContent = zh ? '检索失败，请重试' : 'Search failed. Try again.';
      }
    }, 220);
  };
  document.querySelectorAll('[data-copy]').forEach(a => a.addEventListener('click', async e => {
    if (!navigator.clipboard) return;
    e.preventDefault();
    try {
      await navigator.clipboard.writeText(a.href);
      notify(zh ? '链接已复制' : 'Link copied');
    } catch {window.prompt(zh ? '复制链接' : 'Copy link', a.href);}
  }));
  document.querySelector('#tone').onclick = () => {
    const html = document.documentElement;
    html.dataset.theme = html.dataset.theme === 'dark' ? 'light' : 'dark';
    localStorage.setItem('colophon-theme',html.dataset.theme);
  };
  menu.querySelector('[data-language]').onclick = async e => {
    const language = e.currentTarget.dataset.language;
    document.cookie = 'lang=' + language + '; Path=/; Max-Age=7776000; SameSite=Lax' + (location.protocol === 'https:' ? '; Secure' : '');
    localStorage.setItem('preferred_language',language);
    if (document.querySelector('#store-logout')) {
      await fetch('/api/v1/me/profile',{method:'PATCH', headers:{'Content-Type':'application/json'},body:JSON.stringify({language})}).catch(()=>{});
    }
    location.reload();
  };
  document.querySelector('#store-logout')?.addEventListener('click', async () => {
    try {
      if (!(await fetch('/api/v1/auth/logout',{method:'POST'})).ok) throw Error();
      location.assign('/');
    } catch { notify(zh ? '退出失败，请重试' : 'Logout failed'); }
  });
  for(const a of document.querySelectorAll('.store-bar nav a')) {
    if(a.pathname === location.pathname) a.setAttribute('aria-current','page');
  }
})();
