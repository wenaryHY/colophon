(() => {
  const prose = document.querySelector('.article-content');
  const zh = document.documentElement.lang.startsWith('zh');
  const outline = document.querySelector('.outline');
  const nav = outline.querySelector('nav');
  const headings = [...prose.querySelectorAll('h2,h3')];
  const desktop = matchMedia('(min-width: 1000px)');
  if (headings.length) {
    outline.hidden = false;
    outline.open = desktop.matches;
    desktop.addEventListener('change',() => { outline.open = desktop.matches; });
  }
  const links = headings.map((h,i) => {
    if (!h.id) h.id = 'section-' + (i+1);
    const a = document.createElement('a');
    a.href = '#' + encodeURIComponent(h.id);
    a.textContent = h.textContent;
    a.classList.add(h.localName);
    a.onclick = () => { if(!desktop.matches) outline.open = false; };
    nav.append(a);
    return a;
  });
  const text = prose.innerText;
  const cjk = text.match(/[\u3400-\u9fff]/g)?.length || 0;
  const words = text.match(/[a-zA-Z0-9]+/g)?.length || 0;
  const minutes = Math.max(1, Math.ceil(cjk / 400 + words / 220));
  document.querySelector('#duration').textContent = zh ? '约 ' + minutes + ' 分钟读完' : minutes + ' min read';
  const progress = document.querySelector('#reading-progress');
  let queued = false;
  function refresh() {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {
      queued = false;
      const end = prose.getBoundingClientRect().bottom + scrollY;
      progress.value = Math.min(1, scrollY / Math.max(1,end-innerHeight));
      const active = headings.findLastIndex(h=>h.getBoundingClientRect().top <= 112);
      links.forEach((a,i)=> {
        if (i === Math.max(0,active)) a.setAttribute('aria-current','location');
        else a.removeAttribute('aria-current');
      });
    });
  }
  window.addEventListener('scroll', refresh, {passive:true});
  window.addEventListener('resize',refresh);
  window.addEventListener('load',refresh);
  const smaller = document.querySelector('#smaller');
  const larger = document.querySelector('#larger');
  let size = Number(localStorage.getItem('colophon-prose-size')) || 16.5;
  function adjust(delta) {
    size = Math.min(23.5,Math.max(14.5,size+delta));
    prose.style.fontSize = size + 'px';
    smaller.disabled = size <= 14.5;
    larger.disabled = size >= 23.5;
    refresh();
    if(delta) localStorage.setItem('colophon-prose-size',size);
  }
  smaller.onclick = () => adjust(-1);
  larger.onclick = () => adjust(1);
  adjust(0);
  for (const pre of prose.querySelectorAll('pre')) {
    if(!navigator.clipboard) break;
    const copy = document.createElement('button');
    const label = zh ? '复制代码' : 'Copy code';
    const source = pre.innerText;
    copy.textContent = label;
    copy.onclick = async () => {
      try {
        await navigator.clipboard.writeText(source);
        copy.textContent = zh ? '已复制' : 'Copied';
      } catch {copy.textContent = zh ? '复制失败' : 'Copy failed';}
      setTimeout(()=>{copy.textContent=label;},1800);
    };
    pre.before(copy);
    copy.className = 'copy-code';
  }
})();
