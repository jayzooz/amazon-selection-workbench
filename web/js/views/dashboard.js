/* 今日看板 */
(function () {
  const V = (window.Views = window.Views || {});
  V.dashboard = {
    render: async function (el) {
      let d;
      try {
        d = await window.App.invoke('get_dashboard');
      } catch (e) {
        el.innerHTML = '<div class="card card-pad">' + window.UI.empty(String(e)) +
          '<div style="text-align:center"><button class="btn primary" onclick="App.startCrawl()">立即抓取今日数据</button></div></div>';
        return;
      }
      const o = d.overview;
      const pct = o.unique_items > 0 ? Math.round((o.priced_items / o.unique_items) * 100) : 0;
      const newTxt = (o.new_today === null || o.new_today === undefined) ? '—' : o.new_today;
      const newSub = o.has_history ? ('对比 ' + (o.prev_date || '上一份快照')) : '暂无历史对比（需 ≥2 天）';
      let html = '';
      if (!o.has_history) {
        html += '<div class="banner">当前只有 1 天快照：新上榜数、排名变化与近 7 日趋势需累计 ≥2 天历史后自动生效。数据日期 ' + UI.esc(o.date) + '。</div>';
      }
      html += '<div class="stats">' +
        stat('已抓类目数', o.crawled_categories + ' / ' + o.total_categories, 'Best Sellers + New Releases') +
        stat('商品总数', UI.num(o.unique_items), '去重 ASIN') +
        stat('有价 / 缺价', o.priced_items + ' / ' + o.unpriced_items, '有价占比 ' + pct + '%') +
        stat('今日新上榜', newTxt, newSub) +
        stat('平均潜力分', o.avg_score.toFixed(1), '满分 100') +
        stat('达标商品数', o.qualified, '潜力分 ≥ ' + o.threshold) +
        '</div>';

      html += '<div class="charts-grid">' +
        chartCard('各类目最高潜力分 Top10', '按类目取最高分商品', 'chTopCats') +
        chartCard('价格带分布', '按商品当前价格（美元）', 'chPrice') +
        chartCard('评分分布', '有评分商品占比', 'chRating') +
        chartCard('近 7 日趋势', '商品数 / 新上榜数', 'chTrend') +
        '</div>';

      html += '<div class="card" style="margin-bottom:14px"><div class="card-head"><div class="card-title">潜力商品图片墙</div><div class="card-sub">潜力分 Top12（点击查看详情）</div><div class="spacer"></div></div><div class="wall">';
      d.wall.forEach(s => {
        html += '<div class="wall-item" onclick="App.go(\'detail\',{asin:\'' + UI.esc(s.asin) + '\'})">' +
          '<div class="wall-img">' + UI.img(s.image) + '<span class="wall-score">' + UI.score(s.score) + '</span></div>' +
          '<div class="wall-meta"><div class="wall-title">' + UI.esc(s.title) + '</div><div class="wall-price">' + UI.price(s.price) + '</div></div></div>';
      });
      html += '</div></div>';

      html += '<div class="card"><div class="card-head"><div class="card-title">潜力榜 Top20</div><div class="card-sub">点击任意一行进入单品详情</div><div class="spacer"></div><span class="card-sub">数据更新：' + UI.esc(d.updated_at || '—') + '</span></div>' +
        '<div class="table-wrap" style="padding:8px 8px 6px"><table class="tb"><thead><tr>' +
        '<th>#</th><th>图片</th><th>标题</th><th>类目</th><th>价格</th><th>评分</th><th>评论数</th><th>BSR</th><th>潜力分</th><th>标签</th><th></th>' +
        '</tr></thead><tbody>';
      d.top20.forEach((s, i) => {
        html += '<tr class="clickable" onclick="App.go(\'detail\',{asin:\'' + UI.esc(s.asin) + '\'})">' +
          '<td><span class="rank-badge ' + (i < 3 ? 'top' : '') + '">' + (i + 1) + '</span></td>' +
          '<td>' + UI.img(s.image, 'thumb') + '</td>' +
          '<td><div class="t-title" title="' + UI.esc(s.title) + '">' + UI.esc(s.title) + '</div><div class="muted" style="font-size:11px">' + UI.esc(s.asin) + '</div></td>' +
          '<td>' + UI.esc(s.category_zh) + '</td>' +
          '<td class="price">' + UI.price(s.price) + '</td>' +
          '<td>' + UI.rating(s.rating) + '</td>' +
          '<td>' + UI.num(s.reviews) + '</td>' +
          '<td>#' + s.rank + '</td>' +
          '<td class="score">' + UI.score(s.score) + '</td>' +
          '<td>' + UI.tagsHtml(s.tags) + '</td>' +
          '<td><button class="btn small" onclick="event.stopPropagation();App.addToWatch(\'' + UI.esc(s.asin) + '\')">+ 选品池</button></td>' +
          '</tr>';
      });
      html += '</tbody></table></div></div>';
      el.innerHTML = html;

      try {
        Charts.hbar(document.getElementById('chTopCats'), d.cat_top.map(c => ({ label: c.zh, value: c.score })));
        Charts.bars(document.getElementById('chPrice'), d.price_bands.map(b => b.label), d.price_bands.map(b => b.count));
        Charts.bars(document.getElementById('chRating'), d.rating_dist.map(b => b.label), d.rating_dist.map(b => b.count));
        if (d.trend_enough) {
          Charts.lines(document.getElementById('chTrend'), d.trend.map(t => t.date.slice(5)), d.trend.map(t => t.items), d.trend.map(t => t.new_count));
        } else {
          const box = document.getElementById('chTrend');
          box.outerHTML = '<div class="chart-placeholder"><div class="big">↗</div><div>历史不足 2 天，趋势图将在明天自动生成</div><div style="font-size:11.5px">已有快照：' + d.trend.length + ' 天</div></div>';
        }
      } catch (e) {
        UI.log('chart error: ' + e);
      }
      function stat(label, value, sub) {
        return '<div class="stat"><div class="accent"></div><div class="label">' + label + '</div><div class="value">' + value + '</div><div class="sub">' + sub + '</div></div>';
      }
      function chartCard(title, sub, id) {
        return '<div class="card"><div class="card-head"><div class="card-title">' + title + '</div><div class="card-sub">' + sub + '</div></div><div class="chart-box" id="' + id + '"></div></div>';
      }
    }
  };
})();
