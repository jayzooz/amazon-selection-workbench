/* 类目榜 */
(function () {
  const V = (window.Views = window.Views || {});
  const S = {
    cats: [], slug: null, tab: 'bestsellers', data: null,
    filters: { pmin: '', pmax: '', rmin: '', rmax: '', nmin: '', nmax: '', onlyNew: false },
    sort: { key: 'rank', dir: 1 },
    nodes: {}, expanded: {}, subNode: null, subHeader: '', subRoot: '', subName: '', subLevel: 1
  };
  const MAX_LEVEL = 3;

  function catDot(c) {
    const b = c.best.status, n = c.new_rel.status;
    if (b === 'ok' || n === 'ok') return (b === 'ok' && n === 'ok') ? 'ok' : 'part';
    if (b === 'empty' && n === 'empty') return 'empty';
    if (b === 'pending' && n === 'pending') return 'pending';
    return 'fail';
  }
  function subDot(s) {
    if (s === 'ok') return 'ok';
    if (s === 'empty') return 'empty';
    if (s === 'pending') return 'pending';
    return 'fail';
  }

  V.categories = {
    render: async function (el) {
      S.cats = await window.App.invoke('get_categories');
      if (!S.slug && S.cats.length) {
        const pref = S.cats.find(c => c.best.status === 'ok') || S.cats[0];
        S.slug = window.App.state.categorySlug || pref.slug;
      }
      el.innerHTML = '<div class="page-head"><div class="page-title">类目榜</div>' +
        '<div class="page-desc">全部 ' + S.cats.length + ' 个 Amazon 美国站一级类目 · 可逐级展开子类目（最多 3 层）</div>' +
        '<div class="row" style="margin-left:auto;gap:8px">' +
        '<button class="btn small" onclick="App.startCrawl()">一键全量抓取（80 页）</button></div></div>' +
        '<div class="cat-layout"><div class="card cat-list" id="catList"></div><div id="catRight" style="min-width:0"></div></div>';
      renderList();
      await loadCat();
    }
  };

  function keyOf(root, parent) { return parent ? ('n:' + parent) : ('r:' + root); }

  function renderList() {
    const box = document.getElementById('catList');
    if (!box) return;
    let html = '';
    S.cats.forEach(function (c) {
      const key = keyOf(c.slug, '');
      html += renderRow({
        key: key, root: c.slug, parent: '', level: 0,
        label: c.zh, title: c.name, dot: catDot(c),
        count: (c.best.count || 0) + '/' + (c.new_rel.count || 0),
        active: (c.slug === S.slug && !S.subNode),
        sel: "Views.categories.select('" + UI.esc(c.slug) + "')",
        exp: "Views.categories.toggleNode('" + UI.esc(key) + "','" + UI.esc(c.slug) + "','','1')"
      });
      html += renderChildren(key, c.slug, '', 1);
    });
    box.innerHTML = html;
  }

  function renderChildren(key, root, parent, level) {
    let h = '';
    if (!S.expanded[key] || level > MAX_LEVEL) return h;
    const subs = S.nodes[key] || [];
    if (!subs.length) {
      return '<div class="muted" style="font-size:11px;padding:3px 10px 3px ' + (12 + level * 14) + 'px">加载中或无子类目…</div>';
    }
    subs.forEach(function (n) {
      const ckey = keyOf(n.root || root, n.node);
      const canExpand = level < MAX_LEVEL;
      const sel = "Views.categories.selectSub('" + UI.esc(n.node) + "','" + UI.esc(n.root || root) + "','" +
        UI.esc(n.name).replace(/'/g, "\\'") + "','" + level + "')";
      h += renderRow({
        key: ckey, root: n.root || root, parent: n.node, level: level,
        label: n.name, title: n.name, dot: subDot(n.status),
        count: (n.best_count || 0) + '/' + (n.new_count || 0),
        active: (S.subNode === n.node),
        sel: sel,
        exp: canExpand ? ("Views.categories.toggleNode('" + UI.esc(ckey) + "','" + UI.esc(n.root || root) + "','" + UI.esc(n.node) + "','" + (level + 1) + "')") : null
      });
      h += renderChildren(ckey, n.root || root, n.node, level + 1);
    });
    return h;
  }

  function renderRow(o) {
    const pad = 4 + o.level * 14;
    const expBtn = o.exp
      ? '<button class="btn small ghost" style="padding:0 4px;font-size:11px" onclick="event.stopPropagation();' + o.exp + '" title="展开/加载下一级">' + (S.expanded[o.key] ? '▾' : '▸') + '</button>'
      : '<span style="width:14px;display:inline-block"></span>';
    return '<div class="cat-item ' + (o.active ? 'active' : '') + '" style="padding-left:' + pad + 'px">' +
      expBtn +
      '<span class="row" style="flex:1;min-width:0;cursor:pointer" onclick="' + o.sel + '">' +
      '<span class="dot ' + o.dot + '"></span><span class="zh" title="' + UI.esc(o.title || o.label) + '">' + UI.esc(o.label) + '</span>' +
      '<span style="font-size:11px;opacity:.7">' + o.count + '</span></span></div>';
  }

  V.categories.select = async function (slug) {
    S.slug = slug;
    S.subNode = null;
    S.subHeader = '';
    window.App.state.categorySlug = slug;
    renderList();
    await loadCat();
  };

  V.categories.toggleNode = async function (key, root, parent, level) {
    S.expanded[key] = !S.expanded[key];
    renderList();
    if (S.expanded[key] && !S.nodes[key]) {
      S.nodes[key] = [];
      renderList();
      try {
        S.nodes[key] = await window.App.invoke('fetch_subtree', { root: root, parent: parent, level: Number(level) });
      } catch (e) {
        S.nodes[key] = [];
        UI.toast('加载子类目失败：' + String(e), 'error');
      }
      renderList();
    }
  };

  V.categories.selectSub = async function (node, root, name, level) {
    S.subNode = node;
    S.subHeader = name + '（' + node + '）';
    S.subRoot = root;
    S.subName = name;
    S.subLevel = Number(level || 1);
    renderList();
    const right = document.getElementById('catRight');
    if (!right) return;
    right.innerHTML = '<div class="card card-pad"><div class="muted">读取子类目 ' + UI.esc(name) + ' 数据...</div></div>';
    try {
      const data = await window.App.invoke('get_subnode_data', { node: node });
      if (data) {
        S.data = data;
        renderRight();
      } else {
        right.innerHTML = '<div class="card card-pad"><div class="card-title" style="margin-bottom:10px">' + UI.esc(S.subHeader) + '</div>' +
          '<div class="muted" style="margin-bottom:10px">该子类目尚未抓取数据。</div>' +
          '<button class="btn primary" onclick="Views.categories.fetchSub()">抓取此子类目（双榜 Top30）</button></div>';
      }
    } catch (e) {
      right.innerHTML = '<div class="card card-pad">' + UI.empty(String(e)) + '</div>';
    }
  };

  V.categories.fetchSub = async function () {
    const right = document.getElementById('catRight');
    right.innerHTML = '<div class="card card-pad"><div class="muted">正在抓取子类目 ' + UI.esc(S.subHeader) + '（热销榜 + 新品榜，约 10-30 秒）...</div></div>';
    try {
      S.data = await window.App.invoke('fetch_subnode', { root: S.subRoot, node: S.subNode, name: S.subName });
      renderRight();
      const parentKey = S.subRoot ? keyOf(S.subRoot, '') : null;
      Object.keys(S.nodes).forEach(function (k) {
        const arr = S.nodes[k];
        if (!arr) return;
        const n = arr.find(x => x.node === S.subNode);
        if (n) {
          n.status = (S.data.bestsellers.length || S.data.new_releases.length) ? 'ok' : 'empty';
          n.best_count = S.data.bestsellers.length;
          n.new_count = S.data.new_releases.length;
        }
      });
      renderList();
    } catch (e) {
      right.innerHTML = '<div class="card card-pad">' + UI.empty(String(e)) + '</div>';
    }
  };

  async function loadCat() {
    const right = document.getElementById('catRight');
    if (!right || !S.slug) return;
    right.innerHTML = '<div class="card card-pad"><div class="muted">加载中...</div></div>';
    try {
      S.data = await window.App.invoke('get_category', { slug: S.slug });
    } catch (e) {
      right.innerHTML = '<div class="card card-pad">' + UI.empty(String(e)) + '</div>';
      return;
    }
    renderRight();
  }

  function statusPill(st, label) {
    const ok = st.status === 'ok';
    const empty = st.status === 'empty';
    const txt = ok ? ('成功 ' + st.count + ' 条') : (empty ? '空榜单（无商品）' : (st.status === 'pending' ? '未抓取' : '失败'));
    const retry = (!ok && !empty && st.status === 'failed')
      ? '<button class="btn small ghost" style="margin-left:6px" onclick="App.crawlRetry()">重试</button>' : '';
    return '<span class="status-pill ' + (ok ? 'ok' : empty ? 'empty' : 'fail') + '" title="' + UI.esc(st.error || '') + '">' +
      label + '：' + txt + '</span>' +
      (st.attempts ? '<span class="muted" style="font-size:11.5px;margin-left:4px">尝试 ' + st.attempts + ' 次</span>' : '') + retry;
  }

  function renderRight() {
    const right = document.getElementById('catRight');
    const d = S.data;
    const rows = currentRows();
    right.innerHTML =
      (S.subNode ? '<div class="card card-pad" style="margin-bottom:12px"><div class="row"><div class="card-title">子类目 · ' + UI.esc(S.subHeader) + '</div>' +
        '<button class="btn small ghost" style="margin-left:auto" onclick="Views.categories.fetchSub()">重新抓取</button>' +
        '<button class="btn small ghost" onclick="Views.categories.select(\'' + UI.esc(S.slug) + '\')">返回一级类目</button></div></div>' : '') +
      '<div class="card card-pad" style="margin-bottom:12px">' +
      '<div class="row" style="margin-bottom:8px"><div class="card-title" style="font-size:16px">' + UI.esc(d.zh) + '</div>' +
      '<span class="muted">' + UI.esc(d.name) + '</span><span class="muted">· ' + UI.esc(d.slug) + '</span>' +
      '<span class="muted" style="margin-left:auto;font-size:12px">快照日期 ' + UI.esc(d.date) + '</span></div>' +
      '<div class="row">' + statusPill(d.best_status, '热销榜') + statusPill(d.new_status, '新品榜') + '</div></div>' +
      '<div class="charts-grid" style="grid-template-columns:1fr 1fr">' +
      '<div class="card"><div class="card-head"><div class="card-title">价格 vs 评分</div><div class="card-sub">当前列表</div></div><div class="chart-box" id="catScatter"></div></div>' +
      '<div class="card"><div class="card-head"><div class="card-title">Top10 评分</div><div class="card-sub">按榜单名次</div></div><div class="chart-box" id="catRating"></div></div>' +
      '</div>' +
      '<div class="card">' +
      '<div class="card-head"><div class="tabs">' +
      '<button class="' + (S.tab === 'bestsellers' ? 'active' : '') + '" onclick="Views.categories.tab(\'bestsellers\')">Best Sellers Top30</button>' +
      '<button class="' + (S.tab === 'new-releases' ? 'active' : '') + '" onclick="Views.categories.tab(\'new-releases\')">New Releases Top30</button>' +
      '</div><div class="spacer"></div><span class="card-sub">筛选后 ' + rows.length + ' 条</span></div>' +
      '<div class="filter-row">' +
      '<span class="muted">价格 $</span><input type="text" id="fPmin" placeholder="最低" style="width:62px" value="' + UI.esc(S.filters.pmin) + '" onchange="Views.categories.filter()">' +
      '<span class="muted">-</span><input type="text" id="fPmax" placeholder="最高" style="width:62px" value="' + UI.esc(S.filters.pmax) + '" onchange="Views.categories.filter()">' +
      '<span class="muted" style="margin-left:6px">评分 ≥</span><select id="fRmin" onchange="Views.categories.filter()"><option value="">不限</option>' +
      [4.0, 4.2, 4.4, 4.5, 4.6, 4.8].map(r => '<option value="' + r + '" ' + (String(S.filters.rmin) === String(r) ? 'selected' : '') + '>' + r.toFixed(1) + '</option>').join('') + '</select>' +
      '<span class="muted" style="margin-left:6px">评论数</span><input type="text" id="fNmin" placeholder="最少" style="width:62px" value="' + UI.esc(S.filters.nmin) + '" onchange="Views.categories.filter()">' +
      '<span class="muted">-</span><input type="text" id="fNmax" placeholder="最多" style="width:62px" value="' + UI.esc(S.filters.nmax) + '" onchange="Views.categories.filter()">' +
      '<label class="row" style="gap:4px;margin-left:6px;font-size:12.5px"><input type="checkbox" id="fOnlyNew" ' + (S.filters.onlyNew ? 'checked' : '') + ' onchange="Views.categories.filter()"> 仅新品</label>' +
      '<button class="btn small ghost" style="margin-left:auto" onclick="Views.categories.reset()">重置</button></div>' +
      '<div class="table-wrap" style="padding:0 8px 8px"><table class="tb"><thead><tr>' +
      th('rank', '#') + '<th>图片</th><th>标题</th>' + th('price', '价格') + th('rating', '评分') + th('reviews', '评论数') + '<th>榜单名次</th>' + th('score', '潜力分') + '<th>标签</th><th></th>' +
      '</tr></thead><tbody>' + (rows.length ? rows.map(rowHtml).join('') : '<tr><td colspan="10">' + UI.empty('没有符合筛选条件的商品') + '</td></tr>') + '</tbody></table></div></div>';

    try {
      const pts = rows.filter(r => r.price !== null && r.rating !== null).map(r => ({ price: r.price, rating: r.rating, title: r.title }));
      Charts.scatter(document.getElementById('catScatter'), pts);
      const top10 = rows.slice().sort((a, b) => a.rank - b.rank).slice(0, 10);
      Charts.bars(document.getElementById('catRating'), top10.map(r => '#' + r.rank), top10.map(r => r.rating === null ? 0 : r.rating), { max: 5, color: '#0ea5e9' });
    } catch (e) { UI.log('cat chart error: ' + e); }

    function th(key, label) {
      const arrow = S.sort.key === key ? (S.sort.dir > 0 ? ' ▲' : ' ▼') : '';
      return '<th style="cursor:pointer" onclick="Views.categories.sortBy(\'' + key + '\')">' + label + arrow + '</th>';
    }
  }

  function currentRows() {
    if (!S.data) return [];
    const all = (S.tab === 'bestsellers' ? S.data.bestsellers : S.data.new_releases) || [];
    const f = S.filters;
    const pmin = parseFloat(f.pmin), pmax = parseFloat(f.pmax);
    const rmin = parseFloat(f.rmin);
    const nmin = parseFloat(f.nmin), nmax = parseFloat(f.nmax);
    let rows = all.filter(r => {
      if (!isNaN(pmin) && (r.price === null || r.price < pmin)) return false;
      if (!isNaN(pmax) && (r.price === null || r.price > pmax)) return false;
      if (!isNaN(rmin) && (r.rating === null || r.rating < rmin)) return false;
      if (!isNaN(nmin) && (r.reviews === null || r.reviews < nmin)) return false;
      if (!isNaN(nmax) && (r.reviews === null || r.reviews > nmax)) return false;
      if (f.onlyNew && !r.in_new) return false;
      return true;
    });
    const k = S.sort.key, dir = S.sort.dir;
    rows.sort((a, b) => {
      let av = a[k], bv = b[k];
      if (k === 'price' || k === 'rating') { av = av === null ? 1e9 : av; bv = bv === null ? 1e9 : bv; }
      else if (k === 'reviews') { av = av === null ? -1 : av; bv = bv === null ? -1 : bv; }
      if (av < bv) return -dir;
      if (av > bv) return dir;
      return a.rank - b.rank;
    });
    return rows;
  }

  function rowHtml(r, i) {
    return '<tr class="clickable" onclick="App.go(\'detail\',{asin:\'' + UI.esc(r.asin) + '\'})">' +
      '<td><span class="rank-badge ' + (i < 3 ? 'top' : '') + '">' + (i + 1) + '</span></td>' +
      '<td>' + UI.img(r.image, 'thumb') + '</td>' +
      '<td><div class="t-title" style="max-width:280px" title="' + UI.esc(r.title) + '">' + UI.esc(r.title) + '</div><div class="muted" style="font-size:11px">' + UI.esc(r.asin) + '</div></td>' +
      '<td class="price">' + UI.price(r.price) + '</td>' +
      '<td>' + UI.rating(r.rating) + '</td>' +
      '<td>' + UI.num(r.reviews) + '</td>' +
      '<td>#' + r.rank + '</td>' +
      '<td class="score">' + UI.score(r.score) + '</td>' +
      '<td>' + UI.tagsHtml(r.tags) + '</td>' +
      '<td><button class="btn small" onclick="event.stopPropagation();App.addToWatch(\'' + UI.esc(r.asin) + '\')">+ 选品池</button></td></tr>';
  }

  V.categories.tab = function (t) { S.tab = t; renderRight(); };
  V.categories.filter = function () {
    S.filters.pmin = document.getElementById('fPmin').value.trim();
    S.filters.pmax = document.getElementById('fPmax').value.trim();
    S.filters.rmin = document.getElementById('fRmin').value;
    S.filters.nmin = document.getElementById('fNmin').value.trim();
    S.filters.nmax = document.getElementById('fNmax').value.trim();
    S.filters.onlyNew = document.getElementById('fOnlyNew').checked;
    renderRight();
  };
  V.categories.reset = function () {
    S.filters = { pmin: '', pmax: '', rmin: '', rmax: '', nmin: '', nmax: '', onlyNew: false };
    renderRight();
  };
  V.categories.sortBy = function (key) {
    if (S.sort.key === key) S.sort.dir = -S.sort.dir;
    else S.sort = { key: key, dir: key === 'rank' ? 1 : -1 };
    renderRight();
  };
})();
