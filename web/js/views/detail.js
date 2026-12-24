/* Product detail view */
(function () {
  const V = (window.Views = window.Views || {});
  let current = null;

  V.detail = {
    render: async function (el, params) {
      const asin = (params && params.asin) || window.App.state.lastAsin;
      if (!asin) {
        el.innerHTML = '<div class="card card-pad">' + UI.empty('还没有选择商品：在「今日看板」或「类目榜」点击任意商品即可查看详情') + '</div>';
        return;
      }
      window.App.state.lastAsin = asin;
      el.innerHTML = '<div class="card card-pad"><div class="muted">Loading ' + UI.esc(asin) + ' (first view fetches the detail page, ~2-4s) ...</div></div>';
      try {
        const d = await window.App.invoke('get_item', { asin: asin, force: !!(params && params.force) });
        current = d;
        draw(el, d);
      } catch (e) {
        el.innerHTML = '<div class="card card-pad">' + UI.empty(String(e)) + '</div>';
      }
    }
  };

  function draw(el, d) {
    const it = d.item, dt = d.detail;
    const price = (dt.price !== null && dt.price !== undefined) ? dt.price : it.price;
    const rating = (dt.rating !== null && dt.rating !== undefined) ? dt.rating : it.rating;
    const reviews = (dt.reviews !== null && dt.reviews !== undefined) ? dt.reviews : it.reviews;
    const title = (dt.title && dt.title.length) ? dt.title : it.title;
    const brand = (dt.brand && dt.brand.length) ? dt.brand : null;
    const imgs = [];
    if (it.image) imgs.push(it.image);
    (dt.images || []).forEach(function (u) { if (imgs.indexOf(u) < 0) imgs.push(u); });
    const bsr = dt.bsr_rank ? ('#' + dt.bsr_rank + ' in ' + (dt.bsr_category || '未知')) : '未知';
    const bsrSub = dt.bsr_sub_rank ? ('#' + dt.bsr_sub_rank + ' in ' + (dt.bsr_sub_category || '未知')) : '';
    const crumbs = (dt.breadcrumb && dt.breadcrumb.length) ? dt.breadcrumb.join(' > ') : (it.category || '未知');

    let h = '<div class="page-head"><button class="btn small ghost" onclick="App.back()">← 返回</button><div class="page-title">单品详情</div><div class="muted">' + UI.esc(it.asin) + '</div></div>';
    if (dt.error) h += '<div class="banner">详情页提示：' + UI.esc(dt.error) + '</div>';
    h += '<div class="detail-grid">';

    h += '<div><div class="card card-pad"><div class="gallery-main" id="galMain">' + UI.img(imgs[0] || '', '', 'max-width:94%;max-height:300px;object-fit:contain') + '</div>';
    h += '<div class="gallery-thumbs">' + imgs.slice(0, 9).map(function (u, i) {
      return '<img src="' + UI.esc(u) + '" class="' + (i === 0 ? 'active' : '') + '" onclick="Views.detail.pick(this)" onerror="this.onerror=null;this.src=window.UI.PLACEHOLDER">';
    }).join('') + '</div>';
    h += '<div class="muted" style="font-size:11.5px;margin-top:8px">共 ' + imgs.length + ' 张图（主图 + 详情页副图）</div></div>';

    h += '<div class="card card-pad" style="margin-top:12px"><div class="card-title" style="margin-bottom:8px">潜力分明细</div>';
    (it.breakdown || []).forEach(function (p) {
      h += '<div class="dim-row"><div>' + UI.esc(p.label) + '</div><div class="muted">' + p.weight + '%</div>' +
        '<div class="dim-bar"><i style="width:' + Math.round(p.ratio * 100) + '%"></i></div>' +
        '<div style="text-align:right;font-weight:700">' + Number(p.points).toFixed(2) + '</div>' +
        '<div class="dim-note">' + UI.esc(p.note) + ' ｜ 规则：' + UI.esc(p.rule) + '</div></div>';
    });
    h += '<div class="dim-row" style="border-top:1px solid var(--line);margin-top:6px;padding-top:8px"><div style="font-weight:700">合计</div><div></div><div class="muted">满分 100 分</div><div style="text-align:right;font-weight:800;color:var(--brand);font-size:15px">' + UI.score(it.score) + '</div></div>';
    h += '</div></div>';

    h += '<div><div class="card card-pad">';
    h += '<div style="font-size:16px;font-weight:700;line-height:1.45">' + UI.esc(title) + '</div>';
    h += '<div class="row" style="margin:8px 0 10px"><span class="tag tag-newlist">' + UI.esc(it.category_zh || '类目未知') + '</span>' + UI.tagsHtml(it.tags) + '</div>';
    h += '<div class="chips">' +
      '<div class="chip">潜力分 <b>' + UI.score(it.score) + '</b></div>' +
      '<div class="chip">价格 <b>' + UI.price(price) + '</b></div>' +
      '<div class="chip">评分 <b>' + UI.rating(rating) + '</b></div>' +
      '<div class="chip">评论数 <b>' + UI.num(reviews) + '</b></div>' +
      '<div class="chip">榜单名次 <b>#' + it.rank + '</b></div></div>';
    h += '<div class="row" style="margin-bottom:12px">' +
      '<button class="btn primary" onclick="App.addToWatch(\'' + UI.esc(it.asin) + '\')">+ 加入选品池</button>' +
      '<button class="btn" onclick="App.openUrl(\'' + UI.esc(it.link) + '\')">在浏览器打开</button>' +
      '<button class="btn" onclick="App.copyText(\'' + UI.esc(it.link) + '\')">复制链接</button>' +
      '<button class="btn ghost" onclick="App.go(\'detail\',{asin:\'' + UI.esc(it.asin) + '\',force:true})">重新抓取详情</button></div>';
    h += '<div class="kv">';
    h += '<div class="k">ASIN</div><div>' + UI.esc(it.asin) + '</div>';
    h += '<div class="k">品牌</div><div>' + (brand ? UI.esc(brand) : '<span class="unknown">未知</span>') + '</div>';
    h += '<div class="k">BSR</div><div>' + (bsr ? UI.esc(bsr) : '<span class="unknown">未知</span>') + (bsrSub ? ' · ' + UI.esc(bsrSub) : '') + '</div>';
    h += '<div class="k">类目路径</div><div>' + UI.esc(crumbs) + '</div>';
    h += '<div class="k">数据日期</div><div>榜单快照 ' + UI.esc(d.snapshot_date) + ' · 详情抓取 ' + UI.esc(d.detail_date || '未知') + '</div>';
    h += '</div></div>';

    h += '<div class="card card-pad" style="margin-top:12px"><div class="card-title" style="margin-bottom:6px">五点描述</div>';
    if (bullets(dt).length) {
      h += '<ul class="bullets">' + bullets(dt).map(function (b) { return '<li>' + UI.esc(b) + '</li>'; }).join('') + '</ul>';
    } else {
      h += '<div class="muted">暂无五点描述（<span class="unknown">未知</span>，未抓取到或详情页无此内容）</div>';
    }
    h += '</div>';
    h += '</div></div>';
    el.innerHTML = h;
  }

  function bullets(dt) { return (dt && dt.bullets) ? dt.bullets : []; }

  V.detail.pick = function (img) {
    const main = document.getElementById('galMain');
    if (!main) return;
    main.innerHTML = '<img src="' + UI.esc(img.src) + '" style="max-width:94%;max-height:300px;object-fit:contain" onerror="this.onerror=null;this.src=window.UI.PLACEHOLDER">';
    const all = img.parentNode.querySelectorAll('img');
    for (let i = 0; i < all.length; i++) all[i].classList.remove('active');
    img.classList.add('active');
  };
})();
