/* Shared UI helpers. Classic script: registers window.UI */
(function () {
  const UI = {};
  UI.esc = function (s) {
    return String(s == null ? '' : s)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  };
  UI.price = function (p) {
    return (p === null || p === undefined) ? '<span class="unknown">未知</span>' : '$' + Number(p).toFixed(2);
  };
  UI.priceText = function (p) {
    return (p === null || p === undefined) ? '未知' : '$' + Number(p).toFixed(2);
  };
  UI.rating = function (r) {
    return (r === null || r === undefined) ? '<span class="unknown">未知</span>' : Number(r).toFixed(1);
  };
  UI.ratingText = function (r) {
    return (r === null || r === undefined) ? '未知' : Number(r).toFixed(1);
  };
  UI.num = function (n) {
    return (n === null || n === undefined) ? '<span class="unknown">未知</span>' : Number(n).toLocaleString('en-US');
  };
  UI.numText = function (n) {
    return (n === null || n === undefined) ? '未知' : Number(n).toLocaleString('en-US');
  };
  UI.score = function (s) {
    return (s === null || s === undefined) ? '—' : Number(s).toFixed(1);
  };
  UI.scoreColor = function (s) {
    if (s >= 80) return '#4f46e5';
    if (s >= 70) return '#0ea5e9';
    if (s >= 60) return '#f59e0b';
    return '#94a3b8';
  };
  UI.tagClass = function (t) {
    if (t === '新上榜') return 'tag-new';
    if (t === '稳销') return 'tag-steady';
    if (t === '起价·多offer') return 'tag-offer';
    return 'tag-newlist';
  };
  UI.tagsHtml = function (tags) {
    if (!tags || !tags.length) return '<span class="muted">—</span>';
    return tags.map(t => '<span class="tag ' + UI.tagClass(t) + '">' + UI.esc(t) + '</span>').join('');
  };
  UI.changeHtml = function (c) {
    if (!c || c === '—') return '<span class="muted">—</span>';
    if (c.indexOf('↑') === 0) return '<span class="change-up">' + UI.esc(c) + '</span>';
    if (c.indexOf('↓') === 0) return '<span class="change-down">' + UI.esc(c) + '</span>';
    if (c === '新上榜') return '<span class="tag tag-new">新上榜</span>';
    return '<span class="muted">' + UI.esc(c) + '</span>';
  };
  /* image with placeholder on error */
  const PLACEHOLDER = 'data:image/svg+xml;utf8,' + encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120"><rect width="120" height="120" fill="#f1f5f9"/><text x="60" y="64" font-size="12" text-anchor="middle" fill="#94a3b8">暂无图片</text></svg>');
  UI.PLACEHOLDER = PLACEHOLDER;
  UI.img = function (src, cls, style) {
    const s = src ? UI.esc(src) : '';
    return '<img class="' + (cls || '') + '" ' + (style ? 'style="' + style + '" ' : '') +
      'loading="lazy" src="' + s + '" onerror="this.onerror=null;this.src=window.UI.PLACEHOLDER">';
  };
  UI.toast = function (msg, kind) {
    const root = document.getElementById('toastRoot');
    const d = document.createElement('div');
    d.className = 'toast ' + (kind || '');
    d.textContent = msg;
    root.appendChild(d);
    setTimeout(() => { d.style.opacity = '0'; d.style.transition = 'opacity .3s'; setTimeout(() => d.remove(), 320); }, kind === 'error' ? 5200 : 3200);
  };
  /* modal(title, bodyHtml, buttons[{text, cls, onClick}], wide) -> close() */
  UI.modal = function (title, bodyHtml, buttons, wide) {
    const root = document.getElementById('modalRoot');
    const mask = document.createElement('div');
    mask.className = 'mask';
    mask.innerHTML = '<div class="modal' + (wide ? ' wide' : '') + '"><div class="modal-head"></div><div class="modal-body"></div><div class="modal-foot"></div></div>';
    mask.querySelector('.modal-head').textContent = title;
    mask.querySelector('.modal-body').innerHTML = bodyHtml;
    const foot = mask.querySelector('.modal-foot');
    const close = () => { mask.remove(); };
    (buttons || []).forEach(b => {
      const btn = document.createElement('button');
      btn.className = 'btn ' + (b.cls || '');
      btn.textContent = b.text;
      btn.onclick = () => b.onClick ? b.onClick(close) : close();
      foot.appendChild(btn);
    });
    root.appendChild(mask);
    mask._close = close;
    return { el: mask, close: close };
  };
  UI.empty = function (text) {
    return '<div class="empty"><div class="big">∅</div><div>' + UI.esc(text) + '</div></div>';
  };
  UI.log = function (msg) {
    try { if (window.__TAURI__) window.__TAURI__.core.invoke('js_log', { msg: String(msg) }); } catch (e) { }
  };
  window.addEventListener('error', function (ev) {
    UI.log('JS error: ' + ev.message + ' @ ' + (ev.filename || '') + ':' + (ev.lineno || ''));
  });
  window.addEventListener('unhandledrejection', function (ev) {
    UI.log('JS rejection: ' + (ev.reason && ev.reason.message ? ev.reason.message : ev.reason));
  });
  window.UI = UI;
})();
