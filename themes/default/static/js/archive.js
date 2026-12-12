(() => {
  for (const a of document.querySelectorAll('.browse-links a')) {
    if (location.pathname === a.pathname || location.pathname.startsWith(a.pathname+'/')) a.setAttribute('aria-current','page');
  }
  const field = document.querySelector('.archive-filter');
  if (!field) return;
  const list = [...document.querySelectorAll('.category-card,.tag-item')];
  const status = document.createElement('p');
  status.setAttribute('role','status');
  field.parentNode.after(status);
  field.addEventListener('input', () => {
    const q = field.value.trim().toLocaleLowerCase();
    let count = 0;
    for (const item of list) {
      item.hidden = !item.textContent.toLocaleLowerCase().includes(q);
      if (!item.hidden) count++;
    }
    status.textContent = !q ? '' : document.documentElement.lang.startsWith('zh') ? '匹配 '+count+' 项' : count+' matches';
  });
})();
