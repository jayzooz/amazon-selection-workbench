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
      el.innerHTML = '<div class="card card-pad"><div class="muted">正在读取商品 ' + UI.esc(asin) + ' 详情（首次查看会实时抓取详情页，约 2-4 秒）...</div></div>';
      try {
        const d = await window.App.invoke('get_item', { asin: asin, force: !!(params && params.force) });
        current = d;
        draw(el, d);
        loadAi(asin);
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
      '<button class="btn ghost" onclick="App.go(\'detail\',{asin:\'' + UI.esc(it.asin) + '\',force:true})">重新抓取详情</button>' +
      '<button class="btn" onclick="Views.detail.exportPack(\'' + UI.esc(it.asin) + '\')">导出 AI 分析包</button>' +
      '<button class="btn ghost" onclick="Views.detail.importReviews(\'' + UI.esc(it.asin) + '\')">导入评论(xlsx)</button>' +
      '<button class="btn primary" onclick="Views.detail.fetchC2(\'' + UI.esc(it.asin) + '\')">抓评论</button></div>';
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
    h += '<div class="card card-pad" style="margin-top:12px" id="reviewsCard"><div class="card-title" style="margin-bottom:8px">真实评论 <span class="muted" style="font-size:11.5px" id="reviewsMeta"></span></div><div class="muted" id="reviewsBody">正在检查已导入评论...</div></div>';
    h += '<div class="card card-pad" style="margin-top:12px" id="aiCard"><div class="card-title" style="margin-bottom:8px">AI 分析（WorkBuddy 技能）</div><div class="muted" id="aiBody">正在检查分析结果...</div></div>';
    h += '</div></div>';
    el.innerHTML = h;
    loadReviews(it.asin);
  }

  async function loadAi(asin) {
    const body = document.getElementById('aiBody');
    if (!body) return;
    try {
      const [r, charts] = await Promise.all([
        window.App.invoke('get_ai_result', { asin: asin }),
        window.App.invoke('get_review_charts', { asin: asin })
      ]);
      if (!r && !charts) {
        body.innerHTML = '<div class="muted">尚未生成分析结果。点上方「导出 AI 分析包」，在 WorkBuddy 中用 amazon-review-analyzer / amazon-listing-optimization / amazon-keyword-research 等技能分析，并把结果写到 data/ai_results/' + UI.esc(asin) + '/result.json 后即可在此展示。</div>';
        return;
      }

      // 1) 一屏看懂摘要
      const sum = (charts && charts.summary) || {};
      let h = '<div style="background:var(--card-bg,rgba(127,127,127,.06));border-left:3px solid #ff6a3d;padding:10px 12px;border-radius:6px;margin-bottom:10px">' +
        '<div style="font-size:14.5px;font-weight:700;line-height:1.5;margin-bottom:6px">' + UI.esc(sum.headline || '一句话结论待生成') + '</div>';
      (sum.bullets || []).forEach(function (b) {
        h += '<div style="font-size:12.5px;line-height:1.6;margin:3px 0">' + UI.esc(b) + '</div>';
      });
      h += '</div>';

      // 2) 可视化图表
      const c = (charts && charts.charts) || {};
      const disclaimer = (charts && charts.disclaimer) || '';
      if (!charts || !charts.has_reviews) {
        h += '<div class="banner" style="margin-bottom:10px">' + UI.esc(disclaimer || '无评论数据：请在详情页点「抓评论」或「导入评论(xlsx)」后再来看图。') + '</div>';
      } else {
        h += '<div class="muted" style="font-size:11.5px;margin-bottom:8px">' + UI.esc(disclaimer) +
          (r ? ' · 分析生成 ' + UI.esc(r.generated_at || '未知') : '') + '</div>';
        h += '<div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(300px,1fr));gap:10px">' +
          '<div><div class="card-title" style="font-size:13px;margin-bottom:4px">星级分布（' + charts.sample_n + ' 条样本）</div><div class="kw-chart" id="aiStar" style="height:210px"></div></div>' +
          '<div><div class="card-title" style="font-size:13px;margin-bottom:4px">痛点 / 预期差提及次数</div><div class="kw-chart" id="aiExpect" style="height:210px"></div></div>' +
          '<div><div class="card-title" style="font-size:13px;margin-bottom:4px">评论主题词频次</div><div class="kw-chart" id="aiWords" style="height:240px"></div></div>' +
          '<div><div class="card-title" style="font-size:13px;margin-bottom:4px">痛点 Top（样本频次）</div><div class="kw-chart" id="aiPain" style="height:240px"></div></div>' +
          '</div>';
      }

      // 3) 详细分析折叠
      let detail = '';
      if (r && r.review_insights) {
        detail += '<div class="card-title" style="font-size:13px;margin:8px 0 4px">评论洞察（好评 ' + (c.positive_count || 0) + ' 条 / 差评 ' + (c.negative_count || 0) + ' 条）</div><ul class="bullets">';
        (r.review_insights.pain_points || []).forEach(function (p) { detail += '<li>[痛点·' + UI.esc(p.frequency || '') + '] ' + UI.esc(p.point || '') + '</li>'; });
        (r.review_insights.positive || []).slice(0, 6).forEach(function (x) { detail += '<li>[好评] ' + UI.esc(String(x)) + '</li>'; });
        (r.review_insights.negative || []).slice(0, 6).forEach(function (x) { detail += '<li>[差评] ' + UI.esc(String(x)) + '</li>'; });
        detail += '</ul>';
      }
      if (r && r.listing_audit) {
        detail += '<div class="card-title" style="font-size:13px;margin:8px 0 4px">Listing 诊断</div><ul class="bullets">';
        if (r.listing_audit.title && r.listing_audit.title.issues) r.listing_audit.title.issues.forEach(function (x) { detail += '<li>[标题] ' + UI.esc(String(x)) + '</li>'; });
        if (r.listing_audit.bullets && r.listing_audit.bullets.issues) r.listing_audit.bullets.issues.forEach(function (x) { detail += '<li>[五点] ' + UI.esc(String(x)) + '</li>'; });
        detail += '</ul>';
      }
      if (r && r.keywords) {
        detail += '<div class="card-title" style="font-size:13px;margin:8px 0 4px">关键词建议</div><div class="row" style="gap:6px;flex-wrap:wrap">';
        (r.keywords.primary || []).concat(r.keywords.secondary || []).slice(0, 15).forEach(function (k) { detail += '<span class="tag tag-newlist">' + UI.esc(String(k)) + '</span>'; });
        detail += '</div>';
      }
      if (r && r.suggestions && r.suggestions.length) {
        detail += '<div class="card-title" style="font-size:13px;margin:8px 0 4px">行动建议</div><ul class="bullets">';
        r.suggestions.forEach(function (s) { detail += '<li>[' + UI.esc(s.priority || '') + '] ' + UI.esc(s.title || '') + (s.detail ? '：' + UI.esc(s.detail) : '') + '</li>'; });
        detail += '</ul>';
      }
      if (detail) {
        h += '<details style="margin-top:10px"><summary style="cursor:pointer;font-size:13px;font-weight:600;padding:6px 0">展开详细分析（评论洞察 / Listing / 关键词 / 行动建议）</summary>' +
          '<div style="margin-top:6px">' + detail + '</div></details>';
      }

      // 4) 数据缺口单独一块
      if (r && r.data_gaps && r.data_gaps.length) {
        h += '<div style="margin-top:10px;padding:10px 12px;border-radius:6px;background:rgba(255,170,0,.08);border:1px solid rgba(255,170,0,.25)">' +
          '<div class="card-title" style="font-size:13px;margin-bottom:6px">数据缺口（' + r.data_gaps.length + ' 项）</div><ul class="bullets" style="font-size:12px">';
        r.data_gaps.forEach(function (g) { h += '<li>' + UI.esc(g) + '</li>'; });
        h += '</ul></div>';
      }
      body.innerHTML = h;
      if (charts && charts.has_reviews) renderAiCharts(c);
    } catch (e) {
      body.innerHTML = '<div class="muted">' + UI.esc(String(e)) + '</div>';
    }
  }

  function renderAiCharts(c) {
    const p = window.Charts && Charts.palette ? Charts.palette() : ['#ff6a3d', '#4c9be8', '#4caf50', '#e8a33d', '#9b6dd6'];
    const baseGrid = { left: 74, right: 20, top: 12, bottom: 24 };
    const ax = { axisLine: { show: false }, axisTick: { show: false }, axisLabel: { fontSize: 11 } };
    const mk = function (id, opt) {
      const el = document.getElementById(id);
      if (el && window.Charts) Charts.make(el, opt);
    };
    // 星级分布
    const sd = c.star_dist || [];
    mk('aiStar', {
      tooltip: { trigger: 'axis' },
      grid: baseGrid,
      xAxis: Object.assign({ type: 'value', minInterval: 1 }, ax),
      yAxis: Object.assign({ type: 'category', data: sd.map(x => x.star) }, ax),
      series: [{ type: 'bar', barWidth: 14, data: sd.map(x => x.count), itemStyle: { color: p[0], borderRadius: [0, 4, 4, 0] }, label: { show: true, position: 'right', fontSize: 11 } }]
    });
    // 预期差提及
    const ex = (c.expectations || []).slice().sort((a, b) => b.count - a.count);
    mk('aiExpect', {
      tooltip: { trigger: 'axis' },
      grid: { left: 130, right: 24, top: 10, bottom: 22 },
      xAxis: Object.assign({ type: 'value', minInterval: 1 }, ax),
      yAxis: Object.assign({ type: 'category', data: ex.map(x => x.label) }, ax),
      series: [{ type: 'bar', barWidth: 12, data: ex.map(x => x.count), itemStyle: { color: p[1], borderRadius: [0, 4, 4, 0] }, label: { show: true, position: 'right', fontSize: 11 } }]
    });
    // 主题词频
    const wd = (c.top_words || []).slice().reverse();
    mk('aiWords', {
      tooltip: { trigger: 'axis' },
      grid: { left: 96, right: 24, top: 10, bottom: 22 },
      xAxis: Object.assign({ type: 'value', minInterval: 1 }, ax),
      yAxis: Object.assign({ type: 'category', data: wd.map(x => x.word) }, ax),
      series: [{ type: 'bar', barWidth: 10, data: wd.map(x => x.count), itemStyle: { color: p[2], borderRadius: [0, 4, 4, 0] }, label: { show: true, position: 'right', fontSize: 10 } }]
    });
    // 痛点 Top（真实样本提及次数）
    const pp = (c.pain_points || []).filter(x => x.mentions > 0).slice().reverse();
    mk('aiPain', {
      tooltip: { trigger: 'axis', formatter: function (ps) { const x = pp[ps[0].dataIndex] || {}; return (x.point || '') + '<br/>样本提及 ' + ps[0].value + ' 次'; } },
      grid: { left: 118, right: 24, top: 10, bottom: 22 },
      xAxis: Object.assign({ type: 'value', minInterval: 1 }, ax),
      yAxis: Object.assign({ type: 'category', data: pp.map(x => String(x.point || '').split('（')[0].slice(0, 16)) }, ax),
      series: [{ type: 'bar', barWidth: 14, data: pp.map(x => x.mentions), itemStyle: { color: p[3], borderRadius: [0, 4, 4, 0] }, label: { show: true, position: 'right', fontSize: 11 } }]
    });
  }

  V.detail.exportPack = async function (asin) {
    UI.toast('正在导出分析包...', '');
    try {
      const r = await window.App.invoke('export_ai_pack', { asin: asin });
      UI.modal('AI 分析包已导出', '<div class="muted" style="margin-bottom:8px">目录：' + UI.esc(r.dir) + '</div>' +
        '<div class="muted" style="margin-bottom:8px">文件：' + UI.esc((r.files || []).join(', ')) + '</div>' +
        '<textarea readonly style="width:100%;height:150px;font-size:12px">' + UI.esc(r.prompt) + '</textarea>' +
        '<div class="row" style="margin-top:10px"><button class="btn primary" onclick="App.copyText(' + UI.esc(JSON.stringify(r.prompt)) + ')">复制提示词</button>' +
        '<button class="btn" onclick="App.openPath(' + UI.esc(JSON.stringify(r.dir)) + ')">打开文件夹</button></div>', [{text:'关闭',cls:'primary'}]);
    } catch (e) {
      UI.toast('导出失败：' + String(e), 'error');
    }
  };

  V.detail.importReviews = async function (asin) {
    try {
      const path = await window.App.invoke('pick_reviews_file');
      if (!path) return;
      const n = await window.App.invoke('import_reviews', { asin: asin, path: path });
      UI.toast('已导入 ' + n + ' 条真实评论，重新导出分析包即可带上', 'ok');
      V.detail.exportPack(asin);
    } catch (e) {
      UI.toast('导入评论失败：' + String(e), 'error');
    }
  };

  async function loadReviews(asin) {
    const body = document.getElementById('reviewsBody');
    const meta = document.getElementById('reviewsMeta');
    if (!body) return;
    try {
      const r = await window.App.invoke('get_reviews', { asin: asin });
      if (!r || !(r.items || []).length) {
        body.innerHTML = '<div class="muted">暂无真实评论。点上方「抓评论」一键从 Amazon 抓取（需登录态+代理），或「导入评论(xlsx)」导入卖家精灵评论。</div>';
        if (meta) meta.textContent = '';
        return;
      }
      const items = r.items || [];
      const src = r.source === 'c2' ? 'Amazon 一键抓取' : (r.source === 'xlsx' ? 'xlsx 导入' : (r.source || '未知来源'));
      if (meta) meta.textContent = '· ' + src + ' · ' + items.length + ' 条' + (r.rating ? ' · ' + r.rating + '★' : '') + (r.total ? ' / ' + r.total + ' 评分' : '');
      let h = '<div style="max-height:420px;overflow:auto">';
      for (let i = 0; i < items.length; i++) {
        const x = items[i];
        const star = (x.star !== null && x.star !== undefined) ? ('<span style="color:#f5b301">★' + x.star + '</span> ') : '';
        h += '<div style="padding:8px 0;border-bottom:1px solid rgba(255,255,255,.06)">' +
          '<div style="font-size:13px;font-weight:600">' + star + UI.esc(x.title || '') + '</div>' +
          '<div style="font-size:12px;margin-top:3px;line-height:1.5">' + UI.esc(x.body || '') + '</div>' +
          (x.date ? '<div class="muted" style="font-size:11px;margin-top:2px">' + UI.esc(x.date) + '</div>' : '') +
          '</div>';
      }
      h += '</div>';
      body.innerHTML = h;
    } catch (e) {
      body.innerHTML = '<div class="muted">' + UI.esc(String(e)) + '</div>';
    }
  }

  V.detail.fetchC2 = async function (asin) {
    UI.toast('正在检测抓评论环境...', '');
    try {
      const env = await window.App.invoke('c2_env_check');
      if (!env || !env.ready) {
        UI.modal('抓评论前置条件未就绪', '<div style="line-height:1.7">' + UI.esc(env ? env.hint : '环境检测失败') + '</div>' +
          '<div class="muted" style="margin-top:10px;font-size:12px">步骤：① 打开 FlClash 全局代理（7890）② 在 Edge 登录 Amazon 并完全退出 Edge ③ 运行 tools\\c2\\copy-edge-profile.ps1 拷贝登录态 ④ 回到本页点「抓评论」。</div>',
          [{ text: '知道了', cls: 'primary' }]);
        return;
      }
      UI.toast('环境就绪，正在从 Amazon 抓取评论（约 20-40 秒）...', '');
      const r = await window.App.invoke('fetch_c2_reviews', { asin: asin });
      UI.toast('抓到 ' + r.count + ' 条真实评论，已写入分析包', 'ok');
      await loadReviews(asin);
    } catch (e) {
      UI.modal('抓评论失败', '<div style="line-height:1.6">' + UI.esc(String(e)) + '</div>' +
        '<div class="muted" style="margin-top:10px;font-size:12px">若提示登录态失效：在 Edge 重新登录 Amazon、完全退出 Edge、重跑 copy-edge-profile.ps1 后再试。</div>',
        [{ text: '知道了', cls: 'primary' }]);
    }
  };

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
