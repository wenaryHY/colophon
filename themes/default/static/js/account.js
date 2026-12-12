(() => {
  document.querySelector('[data-back]')?.addEventListener('click', () => history.length > 1 ? history.back() : location.assign('/'));
  document.querySelector('[data-reload]')?.addEventListener('click', () => location.reload());
  const password = document.querySelector('.member-page #password');
  if (password) {
    const label = document.createElement('label');
    label.className = 'reveal';
    const check = document.createElement('input');
    check.type = 'checkbox';
    const text = document.createElement('span');
    const update = lang => {text.textContent = lang.startsWith('en') ? 'Show password' : '显示密码';};
    update(document.documentElement.lang);
    document.querySelectorAll('.lang-btn').forEach(btn => btn.addEventListener('click', () => update(btn.dataset.lang)));
    label.append(check, text);
    password.closest('label').after(label);
    check.addEventListener('change', () => {password.type = check.checked ? 'text' : 'password';});
  }
  const cards = [...document.querySelectorAll('.profile-wrap .content-card')];
  if (!cards.length) return;
  const nav = document.createElement('nav');
  nav.className = 'member-tabs';
  const buttons = cards.map((card,i) => {
    const button = document.createElement('button');
    button.type = 'button';
    button.textContent = card.querySelector('h2').textContent;
    button.dataset.i18n = card.querySelector('h2').dataset.i18n;
    card.id = 'panel-'+i;
    button.setAttribute('aria-controls',card.id);
    button.onclick = () => select(i);
    nav.append(button);
    return button;
  });
  function select(index) {
    buttons.forEach((btn,i) => {
      btn.setAttribute('aria-pressed',String(i === index));
      cards[i].hidden = i !== index;
    });
  }
  cards[0].before(nav);
  select(0);
})();
