/* App shell: nav, routing, crawl progress, updater flow. */
(function () {
  const App = {
    state: { view: 'dashboard', params: {}, threshold: 70, version: '0.1.0', categorySlug: null, lastAsin: null, dark: false, history: [] },
    _crawlModal: null, _logLines: []
  };

  App.invoke = function (cmd, args) {
    return window.__TAURI__.core.invoke(cmd, args || {});
  };
  App.today = function () {
    const d = new Date();
    const p = function (n) { return (n < 10 ? '0' : '') + n; };
    return d.getFullYear() + '-' + p(d.getMonth() + 1) + '-' + p(d.getDate());
  };
  App.dirname = function (p) {
    const i = Math.max(p.lastIndexOf('\\'), p.lastIndexOf('/'));
    return i > 0 ? p.slice(0, i) : p;
  };
  App.setDate = function (d) { const el = document.getElementById('topDate'); if (el) el.textContent = '数据日期 ' + d; };

  const NAV = [
    { id: 'dashboard', label: '今日看板', icon: '▦' },
    { id: 'categories', label: '类目榜', icon: '☰' },
    { id: 'detail', label: '单品详情', icon: '◎' },
    { id: 'watch', label: '选品池', icon: '★' },
    { id: 'report', label: '选品报告', icon: '✎' },
    { sep: true },
    { id: 'keyword', label: '关键词研究', icon: '⌕' },
    { id: 'listing', label: 'Listing 优化', icon: '✎', disabled: true },
    { id: 'ads', label: '广告投放', icon: '▶', disabled: true },
    { id: 'inventory', label: '库存管理', icon: '▣', disabled: true }
  ];

  function buildNav() {
    const nav = document.getElementById('nav');
    nav.innerHTML = NAV.map(function (n) {
      if (n.sep) return '<div class="nav-group-label">后续模块 · 敬请期待</div>';
      if (n.disabled) return '<button class="nav-item disabled" onclick="App.comingSoon(\'' + n.label + '\')"><span class="ico">' + n.icon + '</span>' + n.label + '<span class="nav-badge">敬请期待</span></button>';
      return '<button class="nav-item" data-id="' + n.id + '" onclick="App.go(\'' + n.id + '\')"><span class="ico">' + n.icon + '</span>' + n.label + '</button>';
    }).join('');
  }
  function markNav(id) {
    const items = document.querySelectorAll('#nav .nav-item');
    for (let i = 0; i < items.length; i++) {
      items[i].classList.toggle('active', items[i].getAttribute('data-id') === id);
    }
  }

  App.comingSoon = function (name) {
    UI.toast(name + ' 模块将在后续版本提供，敬请期待', '');
  };

  App.go = function (view, params) {
    if (!window.Views || !window.Views[view]) { UI.toast('模块不存在：' + view, 'error'); return; }
    if (App.state.view && App.state.view !== view) App.state.history.push({ view: App.state.view, params: App.state.params });
    if (App.state.history.length > 20) App.state.history.shift();
    App.state.view = view;
    App.state.params = params || {};
    const titles = { dashboard: '今日看板', categories: '类目榜', detail: '单品详情', watch: '选品池', report: '选品报告', keyword: '关键词研究', settings: '设置' };
    document.getElementById('topTitle').textContent = titles[view] || view;
    markNav(view);
    try { if (window.Charts) Charts.disposeAll(); } catch (e) { }
    const content = document.getElementById('content');
    content.scrollTop = 0;
    window.Views[view].render(content, App.state.params);
  };

  App.back = function () {
    const prev = App.state.history.pop();
    if (!prev) { App.go('dashboard'); return; }
    const h = App.state.history;
    App.state.view = '';
    App.go(prev.view, prev.params);
    App.state.history = h;
  };

  App.setStatus = function (text, cls) {
    const el = document.getElementById('topStatus');
    if (!el) return;
    el.textContent = text;
    el.className = 'top-status ' + (cls || '');
  };

  function ensureCrawlModal() {
    if (App._crawlModal && document.body.contains(App._crawlModal.el)) return App._crawlModal;
    App._crawlModal = UI.modal('正在抓取 Amazon 榜单数据', '' +
      '<div id="crMsg">准备中...</div>' +
      '<div class="progress" style="margin:10px 0 6px"><i id="crBar" style="width:0%"></i></div>' +
      '<div class="row" style="justify-content:space-between"><span class="muted" id="crCount">0 / 0</span><span class="muted" id="crPct">0%</span></div>' +
      '<div class="row" id="crCtl" style="gap:8px;margin:10px 0"><button class="btn small" id="crPause" onclick="App.crawlPause()">暂停</button>' +
      '<button class="btn small" id="crCancel" onclick="App.crawlCancel()">取消</button>' +
      '<button class="btn small ghost" id="crRetry" style="display:none" onclick="App.crawlRetry()">重试失败页</button></div>' +
      '<div class="log-box" id="crLog"></div>', [], true);
    return App._crawlModal;
  }

  function setCrawlProgress(done, total) {
    const pct = total > 0 ? Math.min(100, Math.round(done / total * 100)) : 0;
    const bar = document.getElementById('crBar');
    if (bar) bar.style.width = pct + '%';
    const c = document.getElementById('crCount');
    if (c) c.textContent = done + ' / ' + total;
    const pc = document.getElementById('crPct');
    if (pc) pc.textContent = pct + '%';
  }

  function addCrawlLog(line) {
    const log = document.getElementById('crLog');
    if (!log) return;
    const d = document.createElement('div');
    d.textContent = line;
    log.appendChild(d);
    log.scrollTop = log.scrollHeight;
  }

  App.crawlPause = async function () {
    try { await App.invoke('pause_crawl'); } catch (e) { UI.toast(String(e), 'error'); }
  };
  App.crawlResume = async function () {
    try { await App.invoke('resume_crawl'); } catch (e) { UI.toast(String(e), 'error'); }
  };
  App.crawlCancel = async function () {
    try { await App.invoke('cancel_crawl'); } catch (e) { UI.toast(String(e), 'error'); }
  };
  App.crawlRetry = async function () {
    try { await App.invoke('retry_failed'); } catch (e) { UI.toast(String(e), 'error'); }
  };
  function setCtlState(mode) {
    const pause = document.getElementById('crPause');
    const cancel = document.getElementById('crCancel');
    if (pause) {
      if (mode === 'running') { pause.textContent = '暂停'; pause.onclick = App.crawlPause; pause.disabled = false; }
      else if (mode === 'paused') { pause.textContent = '继续'; pause.onclick = App.crawlResume; pause.disabled = false; }
      else { pause.disabled = true; }
    }
    if (cancel) cancel.disabled = (mode === 'done');
  }

  App.onCrawl = function (p) {
    if (!p) return;
    ensureCrawlModal();
    if (p.kind === 'start') {
      App.setStatus('正在抓取数据...', 'busy');
      const retry = document.getElementById('crRetry');
      if (retry) retry.style.display = 'none';
      setCtlState('running');
      const msg = document.getElementById('crMsg');
      if (msg) msg.textContent = p.message || '开始抓取';
      const log = document.getElementById('crLog');
      if (log) log.innerHTML = '';
      setCrawlProgress(0, p.total || 0);
    } else if (p.kind === 'progress') {
      const msg = document.getElementById('crMsg');
      if (msg) msg.textContent = p.message || p.current || '抓取中';
      setCrawlProgress(p.done, p.total);
    } else if (p.kind === 'log') {
      addCrawlLog(p.message || '');
    } else if (p.kind === 'paused') {
      setCtlState('paused');
      const msg = document.getElementById('crMsg');
      if (msg) msg.textContent = p.message || '已暂停';
      addCrawlLog(p.message || '已暂停');
    } else if (p.kind === 'resumed') {
      setCtlState('running');
      const msg = document.getElementById('crMsg');
      if (msg) msg.textContent = p.message || '已继续抓取';
      addCrawlLog(p.message || '已继续');
    } else if (p.kind === 'done') {
      const s = p.summary;
      const failed = s ? s.pages_failed : 0;
      App.setStatus('就绪', 'ok');
      setCtlState('done');
      const retry = document.getElementById('crRetry');
      if (retry) retry.style.display = failed > 0 ? '' : 'none';
      setCrawlProgress(s && s.aborted ? p.done : (p.total || 1), p.total || 1);
      const msg = document.getElementById('crMsg');
      const extra = s ? ('成功 ' + s.pages_ok + ' 页 / 失败 ' + s.pages_failed + ' 页（验证码 ' + (s.pages_captcha || 0) + ' / 网络错误 ' + (s.pages_network || 0) + '）/ 空榜单 ' + (s.pages_empty || 0) + ' 页 · 去重商品 ' + s.unique_asins + ' 个 · 缺价 ' + s.price_missing + ' 个 · 用时 ' + s.duration_secs + ' 秒') : '';
      if (msg) msg.textContent = (p.message || '抓取完成') + (extra ? ('（' + extra + '）') : '');
      addCrawlLog((p.message || '完成') + (extra ? (' | ' + extra) : ''));
      const m = App._crawlModal;
      if (m) {
        const foot = m.el.querySelector('.modal-foot');
        if (foot && !foot.querySelector('.close-btn')) {
          const b = document.createElement('button');
          b.className = 'btn primary close-btn';
          b.textContent = '关闭并查看结果';
          b.onclick = function () { m.close(); App.refreshCurrent(); };
          foot.appendChild(b);
        }
      }
      UI.toast(s ? (failed ? ('抓取完成，但有 ' + failed + ' 页失败') : '抓取完成') : '抓取完成', failed ? 'error' : 'ok');
    } else if (p.kind === 'error') {
      App.setStatus('抓取出错', 'busy');
      addCrawlLog(p.message || 'error');
    }
  };

  App.refreshCurrent = function () {
    if (App.state.view === 'detail') return;
    App.go(App.state.view, App.state.params);
  };

  App.startCrawl = async function () {
    try {
      UI.toast('正在检测抓取代理/网络...', '');
      const probe = await App.invoke('probe_crawl_proxy');
      if (probe && !probe.ready) {
        UI.modal('代理/网络不可用，已中止抓取', '<div style="line-height:1.7">' + UI.esc(probe.hint) + '</div>' +
          '<div class="muted" style="margin-top:10px;font-size:12px">请打开 FlClash 代理（7890）后，或到「设置 → 抓取代理」调整，再点「刷新数据」。本轮未启动，避免 80 页全部失败。</div>',
          [{ text: '知道了', cls: 'primary' }]);
        return;
      }
      await App.invoke('start_crawl');
    } catch (e) {
      UI.toast(String(e), 'error');
    }
  };

  App.addToWatch = async function (asin) {
    try {
      await App.invoke('watch_add', { asin: asin, priority: 'B', note: '' });
      UI.toast('已加入选品池：' + asin, 'ok');
    } catch (e) {
      UI.toast(String(e), 'error');
    }
  };

  App.copyText = async function (t) {
    try {
      await navigator.clipboard.writeText(t);
      UI.toast('已复制：' + t, 'ok');
    } catch (e) {
      UI.toast('复制失败，请手动复制：' + t, 'error');
    }
  };

  App.openUrl = async function (u) {
    try {
      await App.invoke('open_url', { url: u });
    } catch (e) {
      UI.toast('打开失败：' + e, 'error');
    }
  };

  App.openPath = async function (p) {
    try {
      await App.invoke('open_path', { path: p });
    } catch (e) {
      UI.toast('打开失败：' + e, 'error');
    }
  };

  App.toggleTheme = function () {
    App.state.dark = !document.body.classList.contains('dark');
    document.body.classList.toggle('dark', App.state.dark);
    try { localStorage.setItem('wb-theme', App.state.dark ? 'dark' : 'light'); } catch (e) { }
    const btn = document.getElementById('btnTheme');
    if (btn) btn.textContent = App.state.dark ? '☀ 浅色' : '☾ 深色';
    App.go(App.state.view, App.state.params);
  };

  App.promptUpdate = function (u) {
    const notes = u.notes ? '<pre class="notes">' + UI.esc(u.notes) + '</pre>' : '';
    UI.modal('发现新版本 v' + UI.esc(u.version),
      '<div>当前版本 v' + UI.esc(u.current_version) + '，新版本 <b>v' + UI.esc(u.version) + '</b>' + (u.date ? '（' + UI.esc(u.date) + '）' : '') + '</div>' + notes +
      '<div class="muted" style="margin-top:8px;font-size:12px">点击「立即更新」将下载安装包并自动安装，完成后软件自动重启；也可稍后更新，当前版本继续可用。</div>',
      [{ text: '稍后', onClick: function (close) { close(); } },
       { text: '立即更新', cls: 'primary', onClick: function (close) { close(); App.doUpdate(); } }]);
  };

  App.doUpdate = async function () {
    const m = UI.modal('正在更新', '<div id="updMsg">正在下载并安装更新...</div><div class="progress" style="margin-top:10px"><i style="width:40%;transition:width 1s"></i></div><div class="muted" style="margin-top:8px;font-size:12px">下载完成后会自动运行安装程序并重启，请稍候，不要手动关闭窗口。</div>', [], false);
    try {
      await App.invoke('install_update');
    } catch (e) {
      m.close();
      UI.modal('更新失败', '<div>' + UI.esc(String(e)) + '</div><div class="muted" style="margin-top:8px;font-size:12.5px">当前版本可继续正常使用。可稍后在「设置」中重试检查更新。</div>', [{ text: '知道了', cls: 'primary' }]);
    }
  };

  App.checkUpdate = async function (silent) {
    try {
      const u = await App.invoke('check_update');
      if (u) {
        App.promptUpdate(u);
      } else if (!silent) {
        UI.toast('当前已是最新版本', 'ok');
      }
      return u;
    } catch (e) {
      if (!silent) UI.toast(String(e), 'error');
      return null;
    }
  };

  async function init() {
    buildNav();
    try {
      if (localStorage.getItem('wb-theme') === 'dark') {
        document.body.classList.add('dark');
        App.state.dark = true;
      }
    } catch (e) { }
    const bt = document.getElementById('btnTheme');
    if (bt) {
      bt.textContent = App.state.dark ? '☀ 浅色' : '☾ 深色';
      bt.onclick = App.toggleTheme;
    }
    document.getElementById('btnRefresh').onclick = App.startCrawl;
    document.getElementById('btnUpdate').onclick = function () { App.checkUpdate(false); };
    document.getElementById('btnSettings').onclick = function () { App.go('settings'); };

    try {
      await window.__TAURI__.event.listen('crawl', function (ev) { App.onCrawl(ev.payload); });
      await window.__TAURI__.event.listen('update_progress', function (ev) {
        const p = ev.payload || {};
        const el = document.getElementById('updMsg');
        if (el) el.textContent = p.message || ('更新状态：' + p.stage);
      });
    } catch (e) { UI.log('listen failed: ' + e); }

    try {
      const s = await App.invoke('get_settings');
      App.state.threshold = s.settings.threshold;
      App.state.version = s.version;
      document.getElementById('sidebarFoot').innerHTML = 'v' + UI.esc(s.version) + ' · <span class="upd" onclick="App.checkUpdate(false)">检查更新</span>';
    } catch (e) { UI.log('settings init failed: ' + e); }

    try {
      const st = await App.invoke('get_crawl_status');
      if (st.running) {
        ensureCrawlModal();
        App.setStatus('正在抓取数据...', 'busy');
        const ms = document.getElementById('crMsg');
        if (ms && st.current) ms.textContent = '正在抓取 ' + st.current;
        setCrawlProgress(st.done, st.total);
      }
    } catch (e) { }

    App.go('dashboard');
    setTimeout(function () { App.checkUpdate(true); }, 3500);
    setTimeout(async function () {
      try {
        const st = await App.invoke('get_crawl_status');
        if (st.running) {
          ensureCrawlModal();
          setCrawlProgress(st.done, st.total);
        }
      } catch (e) { }
    }, 1500);
  }

  window.App = App;
  document.addEventListener('DOMContentLoaded', init);
})();

